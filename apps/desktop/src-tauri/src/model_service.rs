//! 单路径模型服务（票 15）：新 Run 选用哪个来源、解析出实际发送用的地址、模型与凭证引用（票 70：每次受理时选用，
//! 凭证在每次实际发送前按引用重读）。
//!
//! - 已保存的设置（票 69）：非秘密设置在核心库，凭证按命名引用经 ④ 凭证库接缝（登录钥匙串）由宿主读取。
//! - P0 的开发接缝：`DURIO_MODEL_*` 环境变量，只保存变量名，值只由宿主解析。设置了任何一项即选用它。
//!
//! 不做模型发现、路由或 fallback；选中的来源缺配置、凭证读不到或含敏感值时明确报告，不改用别的来源、
//! 凭证、账号或服务。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use durio_platform::{CredentialFailure, CredentialStore};
use durio_protocol::app::{
    ActiveModel, CredentialProblem, ModelServiceState, ModelServiceView, ModelSettings,
    ModelSettingsField, ModelSource, SavedModelSettings,
};
use durio_protocol::control::ModelLimits;

use crate::redact::{KnownSecrets, Redactor};
use crate::shared::unpoisoned;

pub const ENV_BASE_URL: &str = "DURIO_MODEL_BASE_URL";
pub const ENV_MODEL_ID: &str = "DURIO_MODEL_ID";
/// 存放上游凭证的环境变量的**名字**。
pub const ENV_CREDENTIAL_VAR: &str = "DURIO_MODEL_CREDENTIAL_ENV";
pub const ENV_LABEL: &str = "DURIO_MODEL_SERVICE";
const PROTOCOL: &str = "openai-responses";
/// 带换行的格式标记与旧版单个 Bearer token 区分开，旧版也无法把整个记录作合法 HTTP 认证头发送。
const CREDENTIAL_RECORD: &str = "durio-model-credential-v1\n";
pub(crate) const CREDENTIAL_PURPOSE_CHANGED: &str =
    "凭证的认证用途与所选模型服务不一致；请保存适用的凭证";

/// 上游端点（票 70）：在地址进入宿主的地方（设置保存、设置读出、开发接缝、旧凭证的已存地址）按真实 URL 解析器解析
/// 一次，路径末尾的斜杠不计。认证用途与实际请求目标都只由它得出，用途相同的地址必定发往同一目标。原文只用于展示。
/// 带查询串或片段的地址不成为端点（票 82）：请求路径接在端点之后，查询串和片段会落在路径前面或被丢弃。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    text: String,
    url: reqwest::Url,
}

impl Endpoint {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut url = reqwest::Url::parse(text).map_err(|e| e.to_string())?;
        if url.query().is_some() || url.fragment().is_some() {
            return Err("不能带查询串（?）或片段（#）；请求路径会接在地址之后".to_owned());
        }
        let path = url.path().trim_end_matches('/').to_owned();
        url.set_path(&path);
        Ok(Self {
            text: text.to_owned(),
            url,
        })
    }

    /// 地址原文（展示用，不拿去发送）。
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub(crate) fn url(&self) -> &reqwest::Url {
        &self.url
    }

    /// 认证用途包含协议、认证方式和端点（含路径）。
    pub(crate) fn purpose(&self) -> String {
        format!("{PROTOCOL} bearer {}", self.url)
    }

    /// 一次请求的实际目标；`path` 为 Provider 请求 `/v1` 之后的路径与查询串。
    /// 拒绝路径穿越、反斜杠、编码分隔符或任何越出已配置端点协议／主机／端口／路径前缀的目标。
    pub(crate) fn target(&self, path: &str) -> Result<reqwest::Url, String> {
        validate_relative_path(path)?;
        let candidate = format!("{}{path}", self.url.as_str().trim_end_matches('/'));
        let resolved =
            reqwest::Url::parse(&candidate).map_err(|e| format!("上游请求地址无效：{e}"))?;
        if resolved.scheme() != self.url.scheme()
            || resolved.username() != self.url.username()
            || resolved.password() != self.url.password()
            || resolved.host() != self.url.host()
            || resolved.port_or_known_default() != self.url.port_or_known_default()
            || resolved.fragment().is_some()
        {
            return Err("请求目标超出了已配置的上游端点".to_owned());
        }
        let base_path = self.url.path().trim_end_matches('/');
        let resolved_path = resolved.path();
        let within_prefix = resolved_path == base_path
            || resolved_path
                .strip_prefix(base_path)
                .is_some_and(|tail| tail.starts_with('/'));
        if !within_prefix {
            return Err("请求路径越出了已配置的上游端点前缀".to_owned());
        }
        Ok(resolved)
    }

    /// 已存的地址原文（旧格式凭证所配的地址）是否与本端点同一认证用途；读不出地址时不是。
    pub(crate) fn same_purpose_as(&self, stored: &str) -> bool {
        Endpoint::parse(stored).is_ok_and(|other| other.purpose() == self.purpose())
    }
}

/// 校验接在端点之后的相对路径与查询串：拒绝控制字符、片段、反斜杠、`.`/`..` 路径段及任意层百分号编码出的
/// 点段、斜杠、反斜杠或控制字符。中继路由与 `Endpoint::target` 共用这一判定。
pub(crate) fn validate_relative_path(path: &str) -> Result<(), String> {
    if path.contains('#') || path.bytes().any(is_control_byte) {
        return Err("请求路径不能包含片段或控制字符".to_owned());
    }
    let path_part = path.split_once('?').map_or(path, |(p, _)| p);
    if path_part.is_empty() {
        return Ok(());
    }
    if !path_part.starts_with('/') {
        return Err("请求路径必须以「/」开头".to_owned());
    }
    if path_part.contains('\\') {
        return Err("请求路径不能包含反斜杠".to_owned());
    }
    for segment in path_part.split('/').skip(1) {
        validate_path_segment(segment)?;
    }
    Ok(())
}

fn is_control_byte(byte: u8) -> bool {
    byte < 0x20 || byte == 0x7f
}

fn validate_path_segment(segment: &str) -> Result<(), String> {
    if segment == "." || segment == ".." {
        return Err("请求路径不能包含「.」或「..」路径段".to_owned());
    }
    let mut current = segment.as_bytes().to_vec();
    for _ in 0..4 {
        let Some(decoded) = percent_decode_once(&current)? else {
            return Ok(());
        };
        if decoded == b"." || decoded == b".." {
            return Err("请求路径不能包含编码后的「.」或「..」路径段".to_owned());
        }
        if decoded
            .iter()
            .any(|&b| matches!(b, b'/' | b'\\' | b'?' | b'#') || is_control_byte(b))
        {
            return Err("请求路径包含不允许的编码字符".to_owned());
        }
        current = decoded;
    }
    if percent_decode_once(&current)?.is_some() {
        return Err("请求路径包含过深的重复百分号编码".to_owned());
    }
    Ok(())
}

/// 展开一层百分号编码；没有 `%` 时返回 `Ok(None)`，遇到残缺或非法 `%XX` 返回 `Err`。
fn percent_decode_once(input: &[u8]) -> Result<Option<Vec<u8>>, String> {
    if !input.contains(&b'%') {
        return Ok(None);
    }
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' {
            if i + 2 >= input.len() {
                return Err("请求路径包含不完整的百分号编码".to_owned());
            }
            let hi = hex_nibble(input[i + 1])
                .ok_or_else(|| "请求路径包含非法的百分号编码".to_owned())?;
            let lo = hex_nibble(input[i + 2])
                .ok_or_else(|| "请求路径包含非法的百分号编码".to_owned())?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    Ok(Some(out))
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

/// Pi adapter 描述所选模型用的固定默认值（票 70）：没有针对任何模型验证过，记入 Binding 时如实标为 adapter 默认。
pub const ADAPTER_LIMITS: ModelLimits = ModelLimits {
    context_window: 128_000,
    max_output_tokens: 16_384,
    reasoning: false,
};

/// 开发接缝：读取一个环境变量。
pub type Environment = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// 选用模型服务、读取凭证所需的来源。
pub struct ModelSources {
    environment: Environment,
    /// ④ 凭证库接缝。
    credentials: Arc<dyn CredentialStore>,
    /// 命名凭证在钥匙串中的 service 名（由应用 identifier 派生）。
    pub keychain_service: String,
    slots: Mutex<HashMap<CredentialRef, CredentialSlot>>,
    secrets: KnownSecrets,
}

type CredentialSlot = Arc<Mutex<CredentialObservation>>;

impl ModelSources {
    pub fn new(
        environment: Environment,
        credentials: Arc<dyn CredentialStore>,
        keychain_service: String,
    ) -> Self {
        Self {
            environment,
            credentials,
            keychain_service,
            slots: Mutex::default(),
            secrets: KnownSecrets::default(),
        }
    }

    pub(crate) fn with_known_secrets(mut self, secrets: KnownSecrets) -> Self {
        self.secrets = secrets;
        self
    }

    pub(crate) fn known_secrets(&self) -> &KnownSecrets {
        &self.secrets
    }

    /// 没有开发接缝、凭证库为空的来源。
    #[cfg(test)]
    pub fn unconfigured() -> Self {
        Self::new(
            Box::new(|_| None),
            Arc::new(crate::test_support::FakeCredentials::default()),
            "app.durio.desktop.test.model-service".into(),
        )
    }

    fn slot(&self, reference: &CredentialRef) -> CredentialSlot {
        unpoisoned(&self.slots)
            .entry(reference.clone())
            .or_default()
            .clone()
    }

    fn keychain_read(&self, name: &str) -> Result<CredentialValue, CredentialFailure> {
        let stored = self.credentials.read(&self.keychain_service, name)?;
        let credential = CredentialValue::decode(stored)?;
        self.secrets.learn(&credential.secret);
        Ok(credential)
    }

    /// 对同名凭证，设置校验和提交、凭证写入、发送登记使用同一把锁。
    pub(crate) fn with_named<T>(
        &self,
        name: &str,
        action: impl FnOnce(&mut NamedCredential<'_>) -> T,
    ) -> T {
        let slot = self.slot(&CredentialRef::Keychain(name.to_owned()));
        action(&mut NamedCredential {
            sources: self,
            name,
            observation: unpoisoned(&slot),
        })
    }

    /// 读取这个引用的实际材料。准备结果跨过无锁窗口后，须经 `with_current` 核对才可派发。
    pub(crate) fn prepare_credential<'a>(
        &'a self,
        upstream: &'a Upstream,
    ) -> Result<PreparedCredential<'a>, String> {
        let slot = self.slot(&upstream.credential);
        let observed = unpoisoned(&slot).record(self.load_credential(&upstream.credential))?;
        observed.check_purpose(&upstream.endpoint)?;
        Ok(PreparedCredential {
            sources: self,
            upstream,
            slot,
            observed,
        })
    }

    fn load_credential(&self, reference: &CredentialRef) -> Result<CredentialValue, String> {
        match reference {
            CredentialRef::Keychain(name) => self
                .keychain_read(name)
                .map_err(|failure| unreadable(failure, name, &self.keychain_service)),
            CredentialRef::Environment(var) => self.environment_credential(var),
        }
    }

    fn environment_credential(&self, var: &str) -> Result<CredentialValue, String> {
        let secret = (self.environment)(var)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("凭证环境变量 {var} 未设置或为空"))?;
        self.secrets.learn(&secret);
        let purpose = (self.environment)(ENV_BASE_URL)
            .and_then(|address| Endpoint::parse(&address).ok())
            .map(|endpoint| endpoint.purpose())
            .ok_or_else(|| "凭证的开发来源没有有效的模型服务地址".to_owned())?;
        Ok(CredentialValue {
            secret,
            purpose: Some(purpose),
        })
    }
}

/// 持有同名凭证的锁，直到设置校验和提交完成。
pub(crate) struct NamedCredential<'a> {
    sources: &'a ModelSources,
    name: &'a str,
    observation: MutexGuard<'a, CredentialObservation>,
}

impl NamedCredential<'_> {
    pub(crate) fn read(&mut self) -> Result<Arc<ObservedCredential>, CredentialFailure> {
        self.observation
            .record(self.sources.keychain_read(self.name))
    }

    pub(crate) fn write(&mut self, purpose: &str, secret: &str) -> Result<(), CredentialFailure> {
        // 用途与秘密在同一钥匙串项中原子更新。SQLite 仍保留旧修订时也无法把新秘密配给旧地址。
        self.observation.current = false;
        let value = format!("{CREDENTIAL_RECORD}{purpose}\n{secret}");
        self.sources
            .credentials
            .write(&self.sources.keychain_service, self.name, &value)?;
        self.sources.secrets.learn(secret);
        Ok(())
    }
}

#[derive(PartialEq, Eq)]
struct CredentialValue {
    secret: String,
    purpose: Option<String>,
}

impl CredentialValue {
    fn decode(stored: String) -> Result<Self, CredentialFailure> {
        let (purpose, secret) = match stored.strip_prefix(CREDENTIAL_RECORD) {
            Some(payload) => {
                let (purpose, secret) =
                    payload.split_once('\n').ok_or(CredentialFailure::NotText)?;
                (Some(purpose.to_owned()), secret)
            }
            None => (None, stored.as_str()),
        };
        if secret.is_empty() || secret.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(CredentialFailure::NotText);
        }
        Ok(Self {
            secret: secret.to_owned(),
            purpose,
        })
    }
}

#[derive(Default)]
struct CredentialObservation {
    last: Option<Arc<ObservedCredential>>,
    current: bool,
}

impl CredentialObservation {
    fn record<E>(
        &mut self,
        read: Result<CredentialValue, E>,
    ) -> Result<Arc<ObservedCredential>, E> {
        self.current = read.is_ok();
        let value = read?;
        let observed = self
            .last
            .as_ref()
            .filter(|last| last.value == value)
            .cloned()
            .unwrap_or_else(|| {
                Arc::new(ObservedCredential {
                    value,
                    version: uuid::Uuid::now_v7().to_string(),
                })
            });
        self.last = Some(observed.clone());
        Ok(observed)
    }
}

/// 宿主本进程的凭证观察版本。同一引用重复读到同一份材料复用标识，标识独立生成。
pub(crate) struct ObservedCredential {
    value: CredentialValue,
    pub(crate) version: String,
}

impl ObservedCredential {
    pub(crate) fn secret(&self) -> &str {
        &self.value.secret
    }

    pub(crate) fn purpose(&self) -> Option<&str> {
        self.value.purpose.as_deref()
    }

    fn check_purpose(&self, endpoint: &Endpoint) -> Result<(), String> {
        if let Some(purpose) = self.purpose()
            && endpoint.purpose() != purpose
        {
            return Err(CREDENTIAL_PURPOSE_CHANGED.to_owned());
        }
        Ok(())
    }
}

pub(crate) struct PreparedCredential<'a> {
    sources: &'a ModelSources,
    upstream: &'a Upstream,
    slot: CredentialSlot,
    observed: Arc<ObservedCredential>,
}

impl PreparedCredential<'_> {
    pub(crate) fn secret(&self) -> &str {
        self.observed.secret()
    }

    /// 与命名凭证写入互斥直至本地发送登记，失效时重新读取。开发接缝每次按当前来源核对。
    pub(crate) fn with_current<T>(
        self,
        use_credential: impl FnOnce(Arc<ObservedCredential>) -> T,
    ) -> Result<T, String> {
        let mut observation = unpoisoned(&self.slot);
        let reference = &self.upstream.credential;
        let credential = match (reference, &observation.last) {
            (CredentialRef::Keychain(_), Some(last))
                if observation.current && Arc::ptr_eq(last, &self.observed) =>
            {
                self.observed
            }
            _ => observation.record(self.sources.load_credential(reference))?,
        };
        credential.check_purpose(&self.upstream.endpoint)?;
        let result = use_credential(credential);
        drop(observation);
        Ok(result)
    }
}

/// 凭证引用（票 70）：Run 冻结的是引用而不是值，每次实际发送前按它重读。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CredentialRef {
    /// 登录钥匙串中的命名凭证（generic password 的账户名）。
    Keychain(String),
    /// 开发接缝：存放凭证的环境变量名。
    Environment(String),
}

/// Run 冻结的上游（票 70）：地址、凭证引用与服务身份，不含凭证值。中继按它发送这个 Run 的每一次请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upstream {
    pub endpoint: Endpoint,
    pub credential: CredentialRef,
    /// 设置修订所属的服务；开发接缝没有服务身份，为 None。
    pub service_id: Option<i64>,
}

/// 选用的结果：给界面看的事实，以及交给 Run 编排的服务（`Ok(None)` 为未配置）。
pub struct Selected {
    pub active: ActiveModel,
    pub service: Result<Option<ModelService>, String>,
}

/// 选用新 Run 的模型服务（票 70：每次受理都按此刻的来源与最新修订选用）：有开发接缝就只看它，否则看最新的设置
/// 修订及其服务的使用状态。停用或撤权的服务不读凭证；已删除的服务等同未配置。失败不改用其他来源。
pub fn select(
    sources: &ModelSources,
    saved: Result<Option<SavedModelSettings>, String>,
) -> Selected {
    match ModelService::from_env(&sources.environment) {
        Ok(Some(service)) => {
            sources.secrets.learn(service.credential());
            return chosen(ModelSource::Environment, Ok(service));
        }
        Err(reason) => return chosen(ModelSource::Environment, Err(reason)),
        Ok(None) => {}
    }
    match saved {
        Ok(None) => Selected {
            active: ActiveModel::NotConfigured,
            service: Ok(None),
        },
        Ok(Some(saved)) => from_saved(&saved, sources),
        Err(e) => chosen(
            ModelSource::Settings { revision: None },
            Err(format!("无法读取已保存的模型服务设置：{e}")),
        ),
    }
}

/// 已保存的最新修订：已删除的服务等同未配置；停用或撤权的不读凭证。
fn from_saved(saved: &SavedModelSettings, sources: &ModelSources) -> Selected {
    if saved.state == ModelServiceState::Deleted {
        return Selected {
            active: ActiveModel::NotConfigured,
            service: Ok(None),
        };
    }
    let service = match unusable_state(saved.state) {
        Some(reason) => Err(reason.to_owned()),
        None => ModelService::from_settings(saved, sources),
    };
    let source = ModelSource::Settings {
        revision: Some(saved.revision),
    };
    chosen(source, service)
}

/// 服务的使用状态为何不能发送；启用时为 None。新 Run 的选用与中继的最终发送判定共用这一说明（票 70）。
pub fn unusable_state(state: ModelServiceState) -> Option<&'static str> {
    match state {
        ModelServiceState::Enabled => None,
        ModelServiceState::Disabled => Some("模型服务已停用；在「模型服务」中重新启用后才会发送"),
        ModelServiceState::Revoked => Some("模型服务的使用授权已撤销；重新启用前不会发送"),
        ModelServiceState::Deleted => Some("模型服务已删除；不会再向它发送"),
    }
}

fn chosen(source: ModelSource, service: Result<ModelService, String>) -> Selected {
    match service {
        Ok(service) => Selected {
            active: ActiveModel::Ready {
                source,
                service: service.view.clone(),
            },
            service: Ok(Some(service)),
        },
        Err(reason) => Selected {
            active: ActiveModel::Unusable {
                source,
                reason: reason.clone(),
            },
            service: Err(reason),
        },
    }
}

/// 设置里哪一项含有凭证值（非秘密设置不能带凭证）。
pub fn carrying(
    settings: &ModelSettings,
    contains_credential: impl Fn(&str) -> bool,
) -> Option<ModelSettingsField> {
    [
        (ModelSettingsField::Label, &settings.label),
        (ModelSettingsField::BaseUrl, &settings.base_url),
        (ModelSettingsField::ModelId, &settings.model_id),
        (
            ModelSettingsField::CredentialName,
            &settings.credential_name,
        ),
    ]
    .into_iter()
    .find(|(_, value)| contains_credential(value))
    .map(|(field, _)| field)
}

/// 设置项在说明文字里的名称。
pub fn field_name(field: ModelSettingsField) -> &'static str {
    match field {
        ModelSettingsField::Label => "服务名称",
        ModelSettingsField::BaseUrl => "地址",
        ModelSettingsField::ModelId => "model ID",
        ModelSettingsField::CredentialName => "凭证引用名",
        ModelSettingsField::Credential => "凭证",
    }
}

/// 凭证库失败在协议里的样子。
pub fn credential_problem(failure: CredentialFailure) -> CredentialProblem {
    match failure {
        CredentialFailure::Missing => CredentialProblem::Missing,
        CredentialFailure::Denied { code } => CredentialProblem::Denied { code },
        CredentialFailure::Unavailable { code } => CredentialProblem::Unavailable { code },
        CredentialFailure::Failed { code } => CredentialProblem::Failed { code },
        CredentialFailure::NotText => CredentialProblem::NotText,
    }
}

/// 读不到命名凭证的说明。
fn unreadable(failure: CredentialFailure, name: &str, service: &str) -> String {
    let what = match failure {
        CredentialFailure::Missing => format!("登录钥匙串中没有命名凭证「{name}」"),
        CredentialFailure::Denied { code } => {
            format!("读取登录钥匙串中的凭证「{name}」被拒绝（OSStatus {code}）")
        }
        CredentialFailure::Unavailable { code } => format!("登录钥匙串不可用（OSStatus {code}）"),
        CredentialFailure::Failed { code } => {
            format!("读取登录钥匙串中的凭证「{name}」失败（OSStatus {code}）")
        }
        CredentialFailure::NotText => format!("登录钥匙串中的凭证「{name}」不是文本"),
    };
    format!("{what}（service {service}）；不会改用其他凭证或服务")
}

/// 已解析的模型服务。凭证只在宿主内存中，经中继注入上游请求。
///
/// 实际发送用的地址与模型 ID 和展示／持久化用的 [`ModelServiceView`] 分开：`view` 里的值已按凭证脱敏，
/// 只交给 UI、Provider Binding 与核心库，不拿去发送。
pub struct ModelService {
    pub view: ModelServiceView,
    /// 选用的来源，受理 Run 时记入 Binding。
    pub source: ModelSource,
    model_id: String,
    upstream: Upstream,
    /// 选用时读到的凭证（受理时的可用性核对与脱敏）；实际发送前另按引用重读。
    credential: String,
}

impl ModelService {
    /// 模型 ID 会随 Run 交给 Gateway，含凭证值时拒绝（脱敏后的 ID 不能用来发送）。
    /// `credential_source` 是凭证来源的描述（不含值），例如「环境变量 MY_KEY」。
    fn new(
        label: &str,
        model_id: &str,
        credential_source: &str,
        upstream: Upstream,
        credential: String,
    ) -> Result<Self, String> {
        let redactor = Redactor::new([credential.clone()]);
        if model_id.contains(&credential) {
            return Err(redactor.redact(&format!(
                "模型 ID 含有{credential_source}的凭证值；模型 ID 会交给 Gateway，不能携带凭证"
            )));
        }
        Ok(Self {
            view: ModelServiceView {
                label: redactor.redact(label),
                model_id: model_id.to_owned(),
                protocol: PROTOCOL.to_owned(),
                base_url: redactor.redact(upstream.endpoint.as_str()),
                credential_source: redactor.redact(credential_source),
            },
            source: ModelSource::Environment,
            model_id: model_id.to_owned(),
            upstream,
            credential,
        })
    }

    pub fn credential(&self) -> &str {
        &self.credential
    }

    /// 本服务冻结给 Run 的上游。
    pub fn upstream(&self) -> &Upstream {
        &self.upstream
    }

    /// 实际发送的模型 ID。
    pub fn model_id(&self) -> &str {
        &self.model_id
    }

    /// 已保存的设置修订：按命名引用从钥匙串读取凭证。设置任何一项含有凭证值都拒绝：
    /// 非秘密设置以明文存在核心库里，不能成为凭证的旁路。
    fn from_settings(saved: &SavedModelSettings, sources: &ModelSources) -> Result<Self, String> {
        let settings = &saved.settings;
        let endpoint = Endpoint::parse(&settings.base_url)
            .map_err(|e| format!("设置修订 {} 的地址无效：{e}", saved.revision))?;
        let upstream = Upstream {
            endpoint,
            credential: CredentialRef::Keychain(settings.credential_name.clone()),
            service_id: Some(saved.service_id),
        };
        let credential = sources.prepare_credential(&upstream)?.secret().to_owned();
        if let Some(field) = carrying(settings, |value| value.contains(&credential)) {
            return Err(format!(
                "设置修订 {} 的{}含有凭证值，已拒绝；凭证只能经命名引用保存在钥匙串中",
                saved.revision,
                field_name(field)
            ));
        }
        let mut service = Self::new(
            &settings.label,
            &settings.model_id,
            &format!(
                "登录钥匙串 {}（设置修订 {}）",
                settings.credential_name, saved.revision
            ),
            upstream,
            credential,
        )?;
        service.source = ModelSource::Settings {
            revision: Some(saved.revision),
        };
        Ok(service)
    }

    /// 从环境读取配置。三项都未设置为「未配置」（Ok(None)）；只设了一部分或凭证变量为空则报告原因。
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Option<Self>, String> {
        let get = |name: &str| get(name).filter(|v| !v.is_empty());
        let required =
            [ENV_BASE_URL, ENV_MODEL_ID, ENV_CREDENTIAL_VAR].map(|name| (name, get(name)));
        if required.iter().all(|(_, value)| value.is_none()) {
            return Ok(None);
        }
        let missing: Vec<&str> = required
            .iter()
            .filter(|(_, value)| value.is_none())
            .map(|(name, _)| *name)
            .collect();
        let [
            (_, Some(base_url)),
            (_, Some(model_id)),
            (_, Some(credential_var)),
        ] = required
        else {
            return Err(format!("模型服务配置不完整，缺少 {}", missing.join("、")));
        };
        let credential = get(&credential_var)
            .ok_or_else(|| format!("凭证环境变量 {credential_var} 未设置或为空"))?;
        let label = get(ENV_LABEL).unwrap_or_else(|| base_url.clone());
        let endpoint = Endpoint::parse(&base_url)
            .map_err(|e| format!("{ENV_BASE_URL} 不是有效的地址：{e}"))?;
        Self::new(
            &label,
            &model_id,
            &format!("环境变量 {credential_var}"),
            Upstream {
                endpoint,
                credential: CredentialRef::Environment(credential_var),
                service_id: None,
            },
            credential,
        )
        .map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn nothing_set_means_not_configured() {
        assert!(matches!(ModelService::from_env(env(&[])), Ok(None)));
    }

    #[test]
    fn a_complete_configuration_resolves_the_credential_by_variable_name() {
        let service = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://127.0.0.1:9/v1"),
            (ENV_MODEL_ID, "fake-model"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
            ("MY_KEY", "sk-synthetic"),
            (ENV_LABEL, "fake-upstream (test)"),
        ]))
        .unwrap()
        .unwrap();

        assert_eq!(service.credential(), "sk-synthetic");
        assert_eq!(service.view.credential_source, "环境变量 MY_KEY");
        assert_eq!(service.view.label, "fake-upstream (test)");
        assert_eq!(service.view.protocol, "openai-responses");
        assert!(!format!("{:?}", service.view).contains("sk-synthetic"));
    }

    #[test]
    fn a_partial_configuration_or_missing_credential_is_reported() {
        let partial = ModelService::from_env(env(&[(ENV_MODEL_ID, "m")]));
        assert!(partial.is_err_and(|e| e.contains(ENV_BASE_URL) && e.contains(ENV_CREDENTIAL_VAR)));

        let no_key = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://x/v1"),
            (ENV_MODEL_ID, "m"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
        ]));
        assert!(no_key.is_err_and(|e| e.contains("MY_KEY")));
    }

    /// 开发接缝的地址在入口解析一次：解析不了的地址不成为可选用的服务。
    #[test]
    fn an_environment_address_that_is_not_a_url_is_reported_when_selected() {
        let selected = ModelService::from_env(env(&[
            (ENV_BASE_URL, "not a url"),
            (ENV_MODEL_ID, "m"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
            ("MY_KEY", "sk-synthetic"),
        ]));
        assert!(
            selected.is_err_and(|e| e.contains(ENV_BASE_URL)),
            "an unparsable address must not be selected"
        );
    }

    /// 票 84：环境变量入口与已存修订一样，带查询串或片段的地址不成为可选用的服务，并说明原因。
    #[test]
    fn an_environment_address_with_a_query_or_fragment_is_reported_when_selected() {
        for address in [
            "http://127.0.0.1:9/v1?api-version=1",
            "http://127.0.0.1:9/v1#frag",
        ] {
            let reason = ModelService::from_env(env(&[
                (ENV_BASE_URL, address),
                (ENV_MODEL_ID, "m"),
                (ENV_CREDENTIAL_VAR, "MY_KEY"),
                ("MY_KEY", "sk-synthetic"),
            ]))
            .err()
            .unwrap_or_else(|| panic!("{address} must not be selected"));
            assert!(
                reason.contains(&format!("{ENV_BASE_URL} 不是有效的地址")),
                "{reason}"
            );
            assert!(reason.contains("查询串（?）或片段（#）"), "{reason}");
        }
    }

    #[test]
    fn shown_metadata_never_carries_the_credential_but_the_upstream_address_is_sent_as_configured()
    {
        let service = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://127.0.0.1:9/k/sk-synthetic/v1"),
            (ENV_MODEL_ID, "fake-model"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
            ("MY_KEY", "sk-synthetic"),
            (ENV_LABEL, "svc sk-synthetic"),
        ]))
        .unwrap()
        .unwrap();

        assert!(!format!("{:?}", service.view).contains("sk-synthetic"));
        assert_eq!(service.view.base_url, "http://127.0.0.1:9/k/[REDACTED]/v1");
        assert_eq!(service.view.label, "svc [REDACTED]");
        assert_eq!(
            service.upstream().endpoint.as_str(),
            "http://127.0.0.1:9/k/sk-synthetic/v1"
        );
        assert_eq!(service.model_id(), "fake-model");

        // 未设名称时以地址作名称，同样脱敏。
        let unnamed = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://x/sk-synthetic/v1"),
            (ENV_MODEL_ID, "m"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
            ("MY_KEY", "sk-synthetic"),
        ]))
        .unwrap()
        .unwrap();
        assert_eq!(unnamed.view.label, "http://x/[REDACTED]/v1");
    }

    #[test]
    fn a_model_id_carrying_the_credential_is_refused_because_the_gateway_would_receive_it() {
        let refused = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://x/v1"),
            (ENV_MODEL_ID, "m-sk-synthetic"),
            (ENV_CREDENTIAL_VAR, "MY_KEY"),
            ("MY_KEY", "sk-synthetic"),
        ]));
        let Err(reason) = refused else {
            panic!("accepted a model id that carries the credential")
        };
        assert!(
            reason.contains("MY_KEY") && !reason.contains("sk-synthetic"),
            "{reason}"
        );

        // 凭证变量名本身含凭证值时，拒绝原因同样不能带出该值。
        let refused = ModelService::from_env(env(&[
            (ENV_BASE_URL, "http://127.0.0.1:9/v1"),
            (ENV_CREDENTIAL_VAR, "KEY_SYNTHETIC_SECRET"),
            ("KEY_SYNTHETIC_SECRET", "SYNTHETIC_SECRET"),
            (ENV_MODEL_ID, "model-SYNTHETIC_SECRET"),
        ]));
        let Err(reason) = refused else {
            panic!("accepted a model id that carries the credential")
        };
        assert!(
            reason.contains("模型 ID") && !reason.contains("SYNTHETIC_SECRET"),
            "{reason}"
        );
    }

    mod selection {
        use std::sync::Arc;

        use durio_platform::CredentialFailure;
        use durio_protocol::app::{
            ActiveModel, CredentialProblem, ModelSettings, ModelSource, SavedModelSettings,
        };

        use super::super::*;
        use crate::test_support::FakeCredentials;

        const SERVICE: &str = "app.durio.desktop.test.model-service";
        const SECRET: &str = "sk-synthetic-keychain-secret";

        fn sources(
            credentials: &Arc<FakeCredentials>,
            env: &'static [(&'static str, &'static str)],
        ) -> ModelSources {
            ModelSources::new(
                Box::new(move |name| {
                    env.iter()
                        .find(|(k, _)| *k == name)
                        .map(|(_, v)| (*v).to_owned())
                }),
                credentials.clone(),
                SERVICE.into(),
            )
        }

        fn saved(
            revision: i64,
            settings: ModelSettings,
        ) -> Result<Option<SavedModelSettings>, String> {
            Ok(Some(SavedModelSettings {
                revision,
                saved_at: 1,
                settings,
                service_id: 1,
                state: durio_protocol::app::ModelServiceState::Enabled,
            }))
        }

        fn opendesign() -> ModelSettings {
            ModelSettings {
                label: "OpenDesign".into(),
                base_url: "https://api.example.test/v1".into(),
                model_id: "model-a".into(),
                credential_name: "opendesign".into(),
            }
        }

        fn keychain(account: &str, value: Result<&str, CredentialFailure>) -> Arc<FakeCredentials> {
            let credentials = Arc::new(FakeCredentials::default());
            credentials.set(SERVICE, account, value);
            credentials
        }

        fn unusable(selected: &Selected) -> (&ModelSource, &str) {
            match &selected.active {
                ActiveModel::Unusable { source, reason } => (source, reason.as_str()),
                other => panic!("expected an unusable selection: {other:?}"),
            }
        }

        #[test]
        fn without_the_development_seam_or_saved_settings_nothing_is_configured() {
            let credentials = Arc::new(FakeCredentials::default());

            let selected = select(&sources(&credentials, &[]), Ok(None));

            assert_eq!(selected.active, ActiveModel::NotConfigured);
            assert!(matches!(selected.service, Ok(None)));
            assert!(credentials.reads().is_empty());
        }

        #[test]
        fn saved_settings_take_their_credential_from_the_keychain_by_its_reference() {
            let credentials = keychain("opendesign", Ok(SECRET));

            let selected = select(&sources(&credentials, &[]), saved(3, opendesign()));

            let service = selected.service.unwrap().unwrap();
            assert_eq!(service.credential(), SECRET);
            assert_eq!(
                service.upstream().endpoint.as_str(),
                "https://api.example.test/v1"
            );
            assert_eq!(service.model_id(), "model-a");
            assert_eq!(
                service.view.credential_source,
                "登录钥匙串 opendesign（设置修订 3）"
            );
            assert_eq!(
                selected.active,
                ActiveModel::Ready {
                    source: ModelSource::Settings { revision: Some(3) },
                    service: service.view.clone(),
                }
            );
            assert_eq!(
                credentials.reads(),
                vec![(SERVICE.to_owned(), "opendesign".to_owned())]
            );
            assert!(!format!("{:?}", selected.active).contains(SECRET));
        }

        #[test]
        fn the_development_seam_is_chosen_explicitly_and_the_keychain_is_not_read() {
            let credentials = keychain("opendesign", Ok(SECRET));
            const ENV: &[(&str, &str)] = &[
                (ENV_BASE_URL, "http://127.0.0.1:9/v1"),
                (ENV_MODEL_ID, "fake-model"),
                (ENV_CREDENTIAL_VAR, "MY_KEY"),
                ("MY_KEY", "sk-env-synthetic"),
            ];

            let selected = select(&sources(&credentials, ENV), saved(3, opendesign()));

            let service = selected.service.unwrap().unwrap();
            assert_eq!(service.credential(), "sk-env-synthetic");
            assert!(matches!(
                selected.active,
                ActiveModel::Ready {
                    source: ModelSource::Environment,
                    ..
                }
            ));
            assert!(
                credentials.reads().is_empty(),
                "the keychain is not consulted"
            );
        }

        #[test]
        fn a_broken_development_seam_is_reported_and_the_saved_settings_are_not_used_instead() {
            let credentials = keychain("opendesign", Ok(SECRET));
            const ENV: &[(&str, &str)] = &[(ENV_MODEL_ID, "fake-model")];

            let selected = select(&sources(&credentials, ENV), saved(3, opendesign()));

            let (source, reason) = unusable(&selected);
            assert_eq!(source, &ModelSource::Environment);
            assert!(reason.contains(ENV_BASE_URL), "{reason}");
            assert!(selected.service.is_err());
            assert!(credentials.reads().is_empty());
        }

        #[test]
        fn a_credential_the_keychain_cannot_give_is_diagnosed_and_no_other_credential_is_tried() {
            let cases = [
                (CredentialFailure::Missing, "没有命名凭证「opendesign」"),
                (
                    CredentialFailure::Denied { code: -128 },
                    "被拒绝（OSStatus -128）",
                ),
                (
                    CredentialFailure::Unavailable { code: -25308 },
                    "登录钥匙串不可用（OSStatus -25308）",
                ),
                (
                    CredentialFailure::Failed { code: -50 },
                    "失败（OSStatus -50）",
                ),
                (CredentialFailure::NotText, "不是文本"),
            ];
            for (failure, expected) in cases {
                let credentials = keychain("opendesign", Err(failure));
                // 另一个引用名下有可用的凭证：不能拿来顶替。
                credentials.set(SERVICE, "other", Ok(SECRET));

                let selected = select(&sources(&credentials, &[]), saved(4, opendesign()));

                let (source, reason) = unusable(&selected);
                assert_eq!(source, &ModelSource::Settings { revision: Some(4) });
                assert!(reason.contains(expected), "{failure:?}: {reason}");
                assert!(reason.contains(SERVICE), "{reason}");
                assert_eq!(
                    selected.service.as_ref().err().map(String::as_str),
                    Some(reason)
                );
                assert_eq!(
                    credentials.reads(),
                    vec![(SERVICE.to_owned(), "opendesign".to_owned())],
                    "{failure:?}"
                );
            }
        }

        #[test]
        fn saved_settings_that_carry_the_credential_are_refused_without_showing_it() {
            for (settings, field) in [
                (
                    ModelSettings {
                        base_url: format!("https://x.test/{SECRET}/v1"),
                        ..opendesign()
                    },
                    "地址",
                ),
                (
                    ModelSettings {
                        label: format!("svc {SECRET}"),
                        ..opendesign()
                    },
                    "服务名称",
                ),
                (
                    ModelSettings {
                        model_id: format!("m-{SECRET}"),
                        ..opendesign()
                    },
                    "model ID",
                ),
            ] {
                let credentials = keychain("opendesign", Ok(SECRET));

                let selected = select(&sources(&credentials, &[]), saved(5, settings));

                let (_, reason) = unusable(&selected);
                assert!(
                    reason.contains(field) && reason.contains("修订 5"),
                    "{reason}"
                );
                assert!(!reason.contains(SECRET), "{reason}");
                assert!(selected.service.is_err());
            }
        }

        /// 票 70：停用或撤权的服务不被选用，也不读取其凭证；已删除的服务不再是可选的配置。
        #[test]
        fn a_disabled_or_revoked_service_is_not_selected_and_a_deleted_one_leaves_nothing() {
            use durio_protocol::app::ModelServiceState;
            for (state, expected) in [
                (ModelServiceState::Disabled, "已停用"),
                (ModelServiceState::Revoked, "使用授权已撤销"),
            ] {
                let credentials = keychain("opendesign", Ok(SECRET));
                let saved = Ok(Some(SavedModelSettings {
                    state,
                    ..saved(3, opendesign()).unwrap().unwrap()
                }));

                let selected = select(&sources(&credentials, &[]), saved);

                let (source, reason) = unusable(&selected);
                assert_eq!(source, &ModelSource::Settings { revision: Some(3) });
                assert!(reason.contains(expected), "{state:?}: {reason}");
                assert!(selected.service.is_err());
                assert!(credentials.reads().is_empty(), "{state:?}");
            }
            let credentials = keychain("opendesign", Ok(SECRET));
            let deleted = Ok(Some(SavedModelSettings {
                state: ModelServiceState::Deleted,
                ..saved(3, opendesign()).unwrap().unwrap()
            }));

            let selected = select(&sources(&credentials, &[]), deleted);

            assert_eq!(selected.active, ActiveModel::NotConfigured);
            assert!(matches!(selected.service, Ok(None)));
            assert!(credentials.reads().is_empty());
        }

        /// 票 70：选用设置修订时记下来源与服务身份，冻结给 Run 的是凭证引用而不是值。
        #[test]
        fn a_selected_revision_freezes_its_address_and_credential_reference_for_the_run() {
            let credentials = keychain("opendesign", Ok(SECRET));

            let service = select(&sources(&credentials, &[]), saved(3, opendesign()))
                .service
                .unwrap()
                .unwrap();

            assert_eq!(service.source, ModelSource::Settings { revision: Some(3) });
            assert_eq!(
                service.upstream(),
                &Upstream {
                    endpoint: Endpoint::parse("https://api.example.test/v1").unwrap(),
                    credential: CredentialRef::Keychain("opendesign".into()),
                    service_id: Some(1),
                }
            );
        }

        #[test]
        fn settings_that_cannot_be_read_leave_the_service_unusable() {
            let credentials = Arc::new(FakeCredentials::default());

            let selected = select(&sources(&credentials, &[]), Err("disk I/O error".into()));

            let (source, reason) = unusable(&selected);
            assert_eq!(source, &ModelSource::Settings { revision: None });
            assert!(reason.contains("disk I/O error"), "{reason}");
            assert!(credentials.reads().is_empty());
        }

        /// 开发接缝的凭证每次读取都按此刻的地址得出认证用途：地址变了不能发往新地址，地址读不出时不可用。
        #[test]
        fn an_environment_credential_is_bound_to_the_address_set_when_it_is_read() {
            let credentials = Arc::new(FakeCredentials::default());
            let upstream = |address: &str| Upstream {
                endpoint: Endpoint::parse(address).unwrap(),
                credential: CredentialRef::Environment("MY_KEY".into()),
                service_id: None,
            };
            let set = sources(
                &credentials,
                &[(ENV_BASE_URL, "https://a.test/v1/"), ("MY_KEY", SECRET)],
            );
            let same = upstream("https://a.test/v1");
            assert_eq!(set.prepare_credential(&same).unwrap().secret(), SECRET);
            let moved = upstream("https://b.test/v1");
            assert_eq!(
                set.prepare_credential(&moved).err().as_deref(),
                Some(CREDENTIAL_PURPOSE_CHANGED)
            );
            let broken = sources(
                &credentials,
                &[(ENV_BASE_URL, "not a url"), ("MY_KEY", SECRET)],
            );
            assert!(
                broken
                    .prepare_credential(&same)
                    .is_err_and(|e| e.contains("没有有效的模型服务地址"))
            );
        }

        /// 读出的设置在入口解析地址：解析不了时不可用，也不读凭证。
        #[test]
        fn a_saved_address_that_is_not_a_url_leaves_the_service_unusable() {
            let credentials = keychain("opendesign", Ok(SECRET));
            let settings = ModelSettings {
                base_url: "not a url".into(),
                ..opendesign()
            };

            let selected = select(&sources(&credentials, &[]), saved(3, settings));

            let (_, reason) = unusable(&selected);
            assert!(reason.contains("地址无效"), "{reason}");
            assert!(credentials.reads().is_empty());
        }

        #[test]
        fn keychain_failures_map_to_their_protocol_problem() {
            for (failure, problem) in [
                (CredentialFailure::Missing, CredentialProblem::Missing),
                (
                    CredentialFailure::Denied { code: -128 },
                    CredentialProblem::Denied { code: -128 },
                ),
                (
                    CredentialFailure::Unavailable { code: -25308 },
                    CredentialProblem::Unavailable { code: -25308 },
                ),
                (
                    CredentialFailure::Failed { code: -50 },
                    CredentialProblem::Failed { code: -50 },
                ),
                (CredentialFailure::NotText, CredentialProblem::NotText),
            ] {
                assert_eq!(credential_problem(failure), problem);
            }
        }

        #[test]
        fn endpoint_target_enforces_origin_and_base_path_prefix_and_rejects_traversal() {
            let prefixed = Endpoint::parse("https://api.example.test:8443/team-a/v1/").unwrap();
            assert_eq!(
                prefixed.target("").unwrap().as_str(),
                "https://api.example.test:8443/team-a/v1"
            );
            assert_eq!(
                prefixed.target("/responses").unwrap().as_str(),
                "https://api.example.test:8443/team-a/v1/responses"
            );
            assert_eq!(
                prefixed
                    .target("/responses?stream=true&hint=../ok")
                    .unwrap()
                    .as_str(),
                "https://api.example.test:8443/team-a/v1/responses?stream=true&hint=../ok"
            );
            assert_eq!(
                prefixed.target("?api-version=2025").unwrap().as_str(),
                "https://api.example.test:8443/team-a/v1?api-version=2025"
            );

            let root = Endpoint::parse("https://api.example.test").unwrap();
            assert_eq!(
                root.target("/responses").unwrap().as_str(),
                "https://api.example.test/responses"
            );
            assert_eq!(
                root.target("").unwrap().as_str(),
                "https://api.example.test/"
            );

            for bad in [
                "/..",
                "/../admin",
                "/../../admin",
                "/responses/../../admin",
                "/.",
                "/./responses",
                "/%2e%2e/admin",
                "/%2E%2e/admin",
                "/.%2e/admin",
                "/%2e./admin",
                "/%2e/responses",
                "/%252e%252e/admin",
                "/%2f..%2fadmin",
                "/%5c..%5cadmin",
                "/..\\admin",
                "/responses\\..\\..\\admin",
                "/responses%00",
                "/responses\t/admin",
                "/responses#frag",
                "/responses?a=1#frag",
                "/%2",
                "/%ZZ",
                "evil",
                "@evil.test/v1",
                ".evil.test/v1",
            ] {
                assert!(
                    prefixed.target(bad).is_err(),
                    "prefixed endpoint must reject {bad:?}: {:?}",
                    prefixed.target(bad)
                );
                assert!(
                    root.target(bad).is_err(),
                    "root endpoint must reject {bad:?}: {:?}",
                    root.target(bad)
                );
            }
        }
    }
}
