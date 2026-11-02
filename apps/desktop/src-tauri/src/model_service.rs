//! P0 的显式模型服务配置（票 15：环境变量引用，只保存变量名，值只由宿主解析）。
//! 不做模型发现、路由或 fallback；缺少配置或凭证时明确报告，不暗换服务。

use durio_protocol::app::ModelServiceView;

use crate::redact::Redactor;

pub const ENV_BASE_URL: &str = "DURIO_MODEL_BASE_URL";
pub const ENV_MODEL_ID: &str = "DURIO_MODEL_ID";
/// 存放上游凭证的环境变量的**名字**。
pub const ENV_CREDENTIAL_VAR: &str = "DURIO_MODEL_CREDENTIAL_ENV";
pub const ENV_LABEL: &str = "DURIO_MODEL_SERVICE";
const PROTOCOL: &str = "openai-responses";

/// 已解析的模型服务。凭证只在宿主内存中，经中继注入上游请求。
///
/// 实际发送用的地址与模型 ID 和展示／持久化用的 [`ModelServiceView`] 分开：`view` 里的值已按凭证脱敏，
/// 只交给 UI、Provider Binding 与核心库，不拿去发送。
pub struct ModelService {
    pub view: ModelServiceView,
    base_url: String,
    model_id: String,
    credential: String,
}

impl ModelService {
    /// 模型 ID 会随 Run 交给 Gateway，含凭证值时拒绝（脱敏后的 ID 不能用来发送）。
    pub fn new(
        label: &str,
        base_url: &str,
        model_id: &str,
        credential_var: &str,
        credential: String,
    ) -> Result<Self, String> {
        let redactor = Redactor::new([credential.clone()]);
        if model_id.contains(&credential) {
            return Err(redactor.redact(&format!(
                "模型 ID 含有 {credential_var} 的凭证值；模型 ID 会交给 Gateway，不能携带凭证"
            )));
        }
        Ok(Self {
            view: ModelServiceView {
                label: redactor.redact(label),
                model_id: model_id.to_owned(),
                protocol: PROTOCOL.to_owned(),
                base_url: redactor.redact(base_url),
                credential_source: redactor.redact(&format!("环境变量 {credential_var}")),
            },
            base_url: base_url.to_owned(),
            model_id: model_id.to_owned(),
            credential,
        })
    }

    pub fn credential(&self) -> &str {
        &self.credential
    }

    /// 实际发送的上游地址（未脱敏，只在宿主中继内使用）。
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 实际发送的模型 ID。
    pub fn model_id(&self) -> &str {
        &self.model_id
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
        Self::new(&label, &base_url, &model_id, &credential_var, credential).map(Some)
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
        assert_eq!(service.base_url(), "http://127.0.0.1:9/k/sk-synthetic/v1");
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
}
