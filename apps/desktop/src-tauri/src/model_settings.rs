//! 模型服务设置（票 69）：查看与保存单路径模型服务的非秘密设置和命名凭证引用。
//!
//! - 设置每次保存追加一个修订；凭证随保存写入登录钥匙串（④ 凭证库接缝），核心库只记引用名。
//! - 新 Run 选用哪个服务在每次受理时确定（[`crate::model_service::select`]，票 70）：保存的修订立即供之后的 Run 使用，
//!   进行中的 Run 保持受理时的选择；界面看到的「新 Run 会选用」也是此刻的结果。
//! - 界面读到的凭证状态是此刻读取钥匙串的结果；秘密不交给界面。

use std::sync::{Arc, Mutex};

use durio_protocol::app::{
    CredentialState, ModelSettings, ModelSettingsField, ModelSettingsView, NotSavedReason,
    SaveModelSettings, SavedModelSettings,
};

use crate::model_service::{
    CREDENTIAL_PURPOSE_CHANGED, Endpoint, ModelSources, NamedCredential, ObservedCredential,
    carrying, credential_problem, field_name, select,
};
use crate::redact::SettingsSecrets;
use crate::store::CoreStore;

pub struct ModelConfig {
    store: Arc<Mutex<CoreStore>>,
    sources: Arc<ModelSources>,
    #[cfg(test)]
    before_persist: Mutex<Option<Box<dyn FnOnce() + Send>>>,
}

impl ModelConfig {
    pub fn new(store: Arc<Mutex<CoreStore>>, sources: Arc<ModelSources>) -> Self {
        Self {
            store,
            sources,
            #[cfg(test)]
            before_persist: Mutex::default(),
        }
    }

    pub(crate) fn sources(&self) -> &Arc<ModelSources> {
        &self.sources
    }

    /// 最新的设置修订、其命名凭证此刻的状态与新 Run 此刻会选用的服务。
    pub fn view(&self) -> Result<ModelSettingsView, String> {
        let saved = CoreStore::lock(&self.store)?
            .model_settings()
            .map_err(|e| format!("无法读取模型服务设置：{e}"))?;
        Ok(self.view_of(saved))
    }

    fn view_of(&self, saved: Option<SavedModelSettings>) -> ModelSettingsView {
        let credential = match &saved {
            None => CredentialState::NotConfigured,
            Some(saved) => match self
                .sources
                .with_named(&saved.settings.credential_name, |named| named.read())
            {
                Ok(_) => CredentialState::Available,
                Err(failure) => CredentialState::Problem {
                    problem: credential_problem(failure),
                },
            },
        };
        let active = select(&self.sources, Ok(saved.clone())).active;
        ModelSettingsView {
            saved,
            credential,
            active,
            keychain_service: self.sources.keychain_service.clone(),
        }
    }

    /// 保存设置修订。提交新凭证时先核对非秘密字段，再把凭证与用途写入命名钥匙串项。
    /// 钥匙串写入失败时核心库不变。最终提交会再次核对宿主已知的秘密。
    pub fn save(&self, settings: ModelSettings, credential: Option<String>) -> SaveModelSettings {
        match self.write(settings, credential) {
            Ok(saved) => SaveModelSettings::Saved {
                view: Box::new(self.view_of(Some(saved))),
            },
            Err(reason) => SaveModelSettings::NotSaved { reason },
        }
    }

    fn write(
        &self,
        settings: ModelSettings,
        credential: Option<String>,
    ) -> Result<SavedModelSettings, NotSavedReason> {
        let (settings, endpoint) = validate(settings)?;
        let new_secret = credential.as_deref();
        let _pending = if let Some(secret) = new_secret {
            check_token(ModelSettingsField::Credential, secret)?;
            Some(self.sources.known_secrets().track_settings_input(secret))
        } else {
            None
        };
        #[cfg(test)]
        self.before_persist();
        self.sources.with_named(&settings.credential_name, |named| {
            self.persist(&settings, &endpoint, new_secret, named)
        })
    }

    fn persist(
        &self,
        settings: &ModelSettings,
        endpoint: &Endpoint,
        new_secret: Option<&str>,
        named: &mut NamedCredential<'_>,
    ) -> Result<SavedModelSettings, NotSavedReason> {
        // 覆盖前仍需识别旧秘密。缺失或拒绝读取时仍可保存设置，让凭证可用性按实际读回报告。
        let current = named.read().ok();
        let known = self.sources.known_secrets();
        if let Some(secret) = new_secret {
            known.with_settings_secrets(|known| reject_sensitive(settings, known, false))?;
            named
                .write(&endpoint.purpose(), secret)
                .map_err(|failure| NotSavedReason::Keychain {
                    problem: credential_problem(failure),
                })?;
        }
        let credential_written = new_secret.is_some();
        let mut store = CoreStore::lock(&self.store)
            .map_err(|detail| store_failed(detail, credential_written))?;
        known.with_settings_secrets(|known| {
            reject_sensitive(settings, known, credential_written)?;
            if !credential_written {
                check_reused_credential(&store, settings, endpoint, current.as_deref())?;
            }
            store
                .save_model_settings(settings)
                .map_err(|error| store_failed(error.to_string(), credential_written))
        })
    }

    #[cfg(test)]
    fn before_persist(&self) {
        let hook = self.before_persist.lock().unwrap().take();
        if let Some(hook) = hook {
            hook();
        }
    }
}

fn check_reused_credential(
    store: &CoreStore,
    settings: &ModelSettings,
    endpoint: &Endpoint,
    current: Option<&ObservedCredential>,
) -> Result<(), NotSavedReason> {
    let permitted = match current.and_then(ObservedCredential::purpose) {
        Some(purpose) => endpoint.purpose() == purpose,
        None => store
            .named_credential_address(&settings.credential_name)
            .map_err(|error| store_failed(error.to_string(), false))?
            .is_none_or(|previous| endpoint.same_purpose_as(&previous)),
    };
    if permitted {
        Ok(())
    } else {
        Err(invalid(
            ModelSettingsField::Credential,
            CREDENTIAL_PURPOSE_CHANGED,
        ))
    }
}

fn reject_sensitive(
    settings: &ModelSettings,
    known: &SettingsSecrets,
    credential_written: bool,
) -> Result<(), NotSavedReason> {
    match carrying(settings, |value| known.contains_secret(value)) {
        None => Ok(()),
        Some(field) if credential_written => Err(store_failed(
            format!("{}含有宿主已知的凭证值", field_name(field)),
            true,
        )),
        Some(field) => Err(NotSavedReason::CarriesCredential { field }),
    }
}

fn store_failed(detail: String, credential_written: bool) -> NotSavedReason {
    NotSavedReason::Store {
        detail,
        credential_written,
    }
}

fn invalid(field: ModelSettingsField, detail: impl Into<String>) -> NotSavedReason {
    NotSavedReason::Invalid {
        field,
        detail: detail.into(),
    }
}

/// 核对并规整用户提交的设置（去掉首尾空白），连同解析出的端点。
fn validate(settings: ModelSettings) -> Result<(ModelSettings, Endpoint), NotSavedReason> {
    let settings = ModelSettings {
        label: settings.label.trim().to_owned(),
        base_url: settings.base_url.trim().to_owned(),
        model_id: settings.model_id.trim().to_owned(),
        credential_name: settings.credential_name.trim().to_owned(),
    };
    check_label(&settings.label)?;
    let endpoint = check_base_url(&settings.base_url)?;
    check_token(ModelSettingsField::ModelId, &settings.model_id)?;
    check_credential_name(&settings.credential_name)?;
    Ok((settings, endpoint))
}

fn check_label(label: &str) -> Result<(), NotSavedReason> {
    let field = ModelSettingsField::Label;
    if label.is_empty() {
        return Err(invalid(field, "服务名称不能为空"));
    }
    if label.chars().any(char::is_control) {
        return Err(invalid(field, "服务名称不能含控制字符"));
    }
    Ok(())
}

/// https；http 只用于本机回环地址（开发与测试用的上游）。地址里不能带用户名或密码：凭证只经命名引用保存。
fn check_base_url(base_url: &str) -> Result<Endpoint, NotSavedReason> {
    let field = ModelSettingsField::BaseUrl;
    let endpoint =
        Endpoint::parse(base_url).map_err(|e| invalid(field, format!("不是有效的地址：{e}")))?;
    let url = endpoint.url();
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(
            field,
            "地址不能带用户名或密码；凭证只经命名引用保存在钥匙串中",
        ));
    }
    match url.scheme() {
        "https" => Ok(endpoint),
        "http" if loopback(url) => Ok(endpoint),
        _ => Err(invalid(field, "只接受 https 地址；http 只用于本机回环地址")),
    }
}

/// 本机回环地址：`localhost`、127.0.0.0/8 或 `::1`。
fn loopback(url: &reqwest::Url) -> bool {
    url.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_start_matches('[')
                .trim_end_matches(']')
                .parse::<std::net::IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    })
}

/// model ID 与凭证都是单个记号：非空，不含空白或控制字符。凭证原样保存，不替用户去掉空白：
/// 含空白或控制字符的值不会是有效的 Bearer 凭证。
fn check_token(field: ModelSettingsField, value: &str) -> Result<(), NotSavedReason> {
    let what = field_name(field);
    if value.is_empty() {
        return Err(invalid(field, format!("{what}不能为空")));
    }
    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid(field, format!("{what}不能含空白或控制字符")));
    }
    Ok(())
}

/// 引用名即钥匙串项的账户名：限定为字母、数字与 `.`、`_`、`-`，最长 64 个字符。
fn check_credential_name(name: &str) -> Result<(), NotSavedReason> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    if name.is_empty() || name.chars().count() > 64 || !name.chars().all(allowed) {
        return Err(invalid(
            ModelSettingsField::CredentialName,
            "凭证引用名须为 1–64 个字母、数字或 . _ -",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use durio_platform::CredentialFailure;
    use durio_protocol::app::{ActiveModel, CredentialProblem, ModelSource};

    use super::*;
    use crate::data_area::AppDataArea;
    use crate::redact::REDACTED;
    use crate::test_support::{FakeCredentials, all_file_bytes, contains};

    const SERVICE: &str = "app.durio.desktop.test.model-service";
    const SECRET: &str = "sk-synthetic-settings-secret";

    struct Fx {
        data: tempfile::TempDir,
        credentials: Arc<FakeCredentials>,
        store: Arc<Mutex<CoreStore>>,
        config: ModelConfig,
    }

    fn fx() -> Fx {
        let data = tempfile::tempdir().unwrap();
        let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
        let store = Arc::new(Mutex::new(CoreStore::open(area).unwrap().0));
        let credentials = Arc::new(FakeCredentials::default());
        let sources = ModelSources::new(Box::new(|_| None), credentials.clone(), SERVICE.into());
        let config = ModelConfig::new(store.clone(), Arc::new(sources));
        Fx {
            data,
            credentials,
            store,
            config,
        }
    }

    fn input() -> ModelSettings {
        ModelSettings {
            label: "  OpenDesign ".into(),
            base_url: " https://api.example.test/v1 ".into(),
            model_id: " model-a ".into(),
            credential_name: " opendesign ".into(),
        }
    }

    fn trimmed() -> ModelSettings {
        ModelSettings {
            label: "OpenDesign".into(),
            base_url: "https://api.example.test/v1".into(),
            model_id: "model-a".into(),
            credential_name: "opendesign".into(),
        }
    }

    fn saved_view(outcome: SaveModelSettings) -> ModelSettingsView {
        match outcome {
            SaveModelSettings::Saved { view } => *view,
            other => panic!("expected the settings to be saved: {other:?}"),
        }
    }

    fn not_saved(outcome: SaveModelSettings) -> NotSavedReason {
        match outcome {
            SaveModelSettings::NotSaved { reason } => reason,
            other => panic!("expected the settings to be refused: {other:?}"),
        }
    }

    impl Fx {
        fn nothing_changed(&self) {
            assert_eq!(self.store.lock().unwrap().model_settings().unwrap(), None);
            assert_eq!(self.credentials.stored(SERVICE, "opendesign"), None);
        }
    }

    #[test]
    fn before_anything_is_saved_the_view_says_so_and_shows_what_this_launch_uses() {
        let fx = fx();

        let view = fx.config.view().unwrap();

        assert_eq!(
            view,
            ModelSettingsView {
                saved: None,
                credential: CredentialState::NotConfigured,
                active: ActiveModel::NotConfigured,
                keychain_service: SERVICE.into(),
            }
        );
        assert!(fx.credentials.reads().is_empty());
    }

    #[test]
    fn saving_puts_the_credential_in_the_keychain_and_only_its_reference_in_the_store() {
        let fx = fx();

        let view = saved_view(fx.config.save(input(), Some(SECRET.into())));

        let stored = fx
            .config
            .sources
            .with_named("opendesign", |named| named.read())
            .unwrap();
        assert_eq!(stored.secret(), SECRET);
        let saved = view.saved.clone().unwrap();
        assert_eq!(saved.settings, trimmed());
        assert_eq!(view.credential, CredentialState::Available);
        assert_eq!(
            fx.config.view().unwrap(),
            view,
            "the view reads back what was saved"
        );
        assert!(!serde_json::to_string(&view).unwrap().contains(SECRET));
        for (path, bytes) in all_file_bytes(fx.data.path()) {
            assert!(
                !contains(&bytes, SECRET),
                "credential in {}",
                path.display()
            );
        }
    }

    #[test]
    fn saving_without_a_credential_keeps_the_one_already_in_the_keychain() {
        let fx = fx();
        fx.credentials.set(SERVICE, "opendesign", Ok(SECRET));

        let view = saved_view(fx.config.save(input(), None));

        assert_eq!(view.credential, CredentialState::Available);
        assert_eq!(
            fx.credentials.stored(SERVICE, "opendesign").as_deref(),
            Some(SECRET)
        );

        let same_purpose = ModelSettings {
            base_url: "https://API.example.test:443/v1/".into(),
            ..trimmed()
        };
        let saved = saved_view(fx.config.save(same_purpose, None));
        let another_endpoint = ModelSettings {
            base_url: "https://other.example.test/v1".into(),
            ..trimmed()
        };
        let result = fx.config.save(another_endpoint, None);
        assert!(
            matches!(
                result,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::Invalid {
                        field: ModelSettingsField::Credential,
                        ..
                    }
                }
            ),
            "a legacy key reference was transferred to another authentication purpose without an explicit credential"
        );
        assert_eq!(fx.config.view().unwrap(), saved);
    }

    const ROTATED: &str = "sk-synthetic-replacement-secret";

    #[test]
    fn a_save_without_a_new_key_cannot_commit_settings_containing_a_concurrently_saved_key() {
        let fx = fx();
        let config = Arc::new(fx.config);
        saved_view(config.save(input(), Some(SECRET.into())));
        let competing = config.clone();
        *config.before_persist.lock().unwrap() = Some(Box::new(move || {
            saved_view(competing.save(input(), Some(ROTATED.into())));
        }));

        let result = config.save(
            ModelSettings {
                label: format!("Service {ROTATED}"),
                ..trimmed()
            },
            None,
        );

        assert!(
            matches!(
                result,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::CarriesCredential {
                        field: ModelSettingsField::Label
                    }
                }
            ),
            "a metadata save validated against a superseded key and published its replacement"
        );
        let stored = config.view().unwrap();
        assert_eq!(stored.saved.unwrap().settings, trimmed());
        for (path, bytes) in all_file_bytes(fx.data.path()) {
            assert!(
                !contains(&bytes, ROTATED),
                "credential in {}",
                path.display()
            );
        }
    }

    #[test]
    fn overlapping_saves_protect_pending_inputs_and_keep_independently_observed_credentials() {
        let fx = fx();
        let config = Arc::new(fx.config);
        let other = config.clone();
        let settings = ModelSettings {
            label: format!("Service {SECRET}"),
            ..trimmed()
        };
        let competing = ModelSettings {
            credential_name: "competing".into(),
            ..settings.clone()
        };
        let label_carries_credential = || NotSavedReason::CarriesCredential {
            field: ModelSettingsField::Label,
        };
        *config.before_persist.lock().unwrap() = Some(Box::new(move || {
            let snapshot = other.sources.known_secrets().redactor();
            assert_eq!(
                not_saved(other.save(competing.clone(), Some(SECRET.into()))),
                label_carries_credential()
            );
            assert_eq!(
                not_saved(other.save(competing.clone(), None)),
                label_carries_credential(),
                "the first input still protects settings after the same-value save has ended"
            );
            fx.credentials.set(SERVICE, "competing", Ok(SECRET));
            saved_view(other.save(
                ModelSettings {
                    label: "Another service".into(),
                    ..competing
                },
                None,
            ));
            assert_eq!(
                snapshot.redact(SECRET),
                SECRET,
                "redaction snapshots must not retain an unconfirmed settings input"
            );
        }));

        assert_eq!(
            not_saved(config.save(settings, Some(SECRET.into()))),
            label_carries_credential()
        );
        assert_eq!(
            config.sources.known_secrets().redactor().redact(SECRET),
            REDACTED,
            "ending the first save must preserve the value read from the credential store"
        );
    }

    #[test]
    fn rotating_a_reference_refuses_non_secret_settings_containing_a_previously_observed_key() {
        let fx = fx();
        let first = saved_view(fx.config.save(input(), Some(SECRET.into())));
        let stored = fx.credentials.stored(SERVICE, "opendesign");
        let edited = ModelSettings {
            label: format!("Service {SECRET}"),
            ..trimmed()
        };

        let result = fx.config.save(edited.clone(), Some(ROTATED.into()));

        assert!(
            matches!(
                result,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::CarriesCredential {
                        field: ModelSettingsField::Label
                    }
                }
            ),
            "validating the replacement alone allowed the existing key into a non-secret field"
        );
        assert_eq!(fx.config.view().unwrap(), first);
        assert_eq!(fx.credentials.stored(SERVICE, "opendesign"), stored);

        let rotated = saved_view(fx.config.save(input(), Some(ROTATED.into())));
        let retry = fx.config.save(edited, None);
        assert!(
            matches!(
                retry,
                SaveModelSettings::NotSaved {
                    reason: NotSavedReason::CarriesCredential {
                        field: ModelSettingsField::Label
                    }
                }
            ),
            "rotation discarded an already known secret from the settings boundary"
        );
        assert_eq!(fx.config.view().unwrap(), rotated);
    }

    #[test]
    fn the_view_reports_a_reference_the_keychain_cannot_give() {
        for failure in [
            CredentialFailure::Missing,
            CredentialFailure::Denied { code: -128 },
            CredentialFailure::Unavailable { code: -25308 },
        ] {
            let fx = fx();
            saved_view(fx.config.save(input(), None));
            fx.credentials.set(SERVICE, "opendesign", Err(failure));

            let view = fx.config.view().unwrap();

            assert_eq!(
                view.credential,
                CredentialState::Problem {
                    problem: crate::model_service::credential_problem(failure)
                }
            );
            assert_eq!(
                view.saved.unwrap().settings,
                trimmed(),
                "the settings are still shown"
            );
        }
    }

    #[test]
    fn a_failed_keychain_write_saves_nothing() {
        let fx = fx();
        fx.credentials
            .fail_writes(CredentialFailure::Denied { code: -61 });

        let reason = not_saved(fx.config.save(input(), Some(SECRET.into())));

        assert_eq!(
            reason,
            NotSavedReason::Keychain {
                problem: CredentialProblem::Denied { code: -61 }
            }
        );
        fx.nothing_changed();

        let retry = ModelSettings {
            label: format!("Service {SECRET}"),
            ..trimmed()
        };
        let view = saved_view(fx.config.save(retry.clone(), None));
        assert_eq!(view.saved.unwrap().settings, retry);
    }

    #[test]
    fn a_failed_store_write_keeps_the_settings_and_says_the_credential_was_written() {
        let fx = fx();
        fx.store.lock().unwrap().inject_failure_for_test(
            "CREATE TRIGGER no_settings BEFORE INSERT ON model_settings
             BEGIN SELECT RAISE(ABORT, 'synthetic settings write failure'); END;",
        );

        let reason = not_saved(fx.config.save(input(), Some(SECRET.into())));

        assert!(
            matches!(&reason, NotSavedReason::Store { detail, credential_written: true }
                if detail.contains("synthetic settings write failure")),
            "{reason:?}"
        );
        assert_eq!(fx.store.lock().unwrap().model_settings().unwrap(), None);
        assert_eq!(
            fx.config.sources.known_secrets().redactor().redact(SECRET),
            REDACTED,
            "the successful credential write must be protected even when SQLite rejects the settings"
        );
    }

    #[test]
    fn a_refused_credential_does_not_block_a_later_valid_save() {
        let fx = fx();

        assert_eq!(
            not_saved(fx.config.save(input(), Some("http".into()))),
            NotSavedReason::CarriesCredential {
                field: ModelSettingsField::BaseUrl
            }
        );
        fx.nothing_changed();

        let view = saved_view(fx.config.save(input(), Some(SECRET.into())));
        assert_eq!(view.saved.unwrap().settings, trimmed());
        assert_eq!(
            fx.config
                .sources
                .known_secrets()
                .redactor()
                .redact(&trimmed().base_url),
            trimmed().base_url
        );
    }

    #[test]
    fn settings_that_carry_the_credential_are_refused_before_anything_is_written() {
        let cases = [
            (
                ModelSettings {
                    base_url: format!("https://x.test/{SECRET}/v1"),
                    ..trimmed()
                },
                ModelSettingsField::BaseUrl,
            ),
            (
                ModelSettings {
                    label: format!("svc {SECRET}"),
                    ..trimmed()
                },
                ModelSettingsField::Label,
            ),
            (
                ModelSettings {
                    model_id: format!("m-{SECRET}"),
                    ..trimmed()
                },
                ModelSettingsField::ModelId,
            ),
        ];
        for (settings, field) in cases {
            let fx = fx();

            let reason = not_saved(fx.config.save(settings, Some(SECRET.into())));

            assert_eq!(reason, NotSavedReason::CarriesCredential { field });
            assert!(!format!("{reason:?}").contains(SECRET));
            fx.nothing_changed();
        }
    }

    #[test]
    fn settings_that_carry_the_credential_already_in_the_keychain_are_refused_too() {
        let fx = fx();
        fx.credentials.set(SERVICE, "opendesign", Ok(SECRET));

        let reason = not_saved(fx.config.save(
            ModelSettings {
                model_id: format!("m-{SECRET}"),
                ..trimmed()
            },
            None,
        ));

        assert_eq!(
            reason,
            NotSavedReason::CarriesCredential {
                field: ModelSettingsField::ModelId
            }
        );
        assert_eq!(fx.store.lock().unwrap().model_settings().unwrap(), None);
    }

    #[test]
    fn invalid_settings_are_refused_with_the_field_and_nothing_is_written() {
        let cases: [(ModelSettings, Option<&str>, ModelSettingsField, &str); 15] = [
            (
                ModelSettings {
                    label: "  ".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::Label,
                "不能为空",
            ),
            (
                ModelSettings {
                    base_url: "not a url".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "不是有效的地址",
            ),
            (
                ModelSettings {
                    base_url: "http://api.example.test/v1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "https",
            ),
            (
                ModelSettings {
                    base_url: "ftp://api.example.test/v1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "https",
            ),
            (
                ModelSettings {
                    base_url: "https://user:pw@api.example.test/v1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "用户名或密码",
            ),
            (
                ModelSettings {
                    base_url: "https://user@api.example.test/v1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "用户名或密码",
            ),
            (
                ModelSettings {
                    base_url: "https://:pw@api.example.test/v1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "用户名或密码",
            ),
            (
                ModelSettings {
                    base_url: "https://api.example.test/v1?k=1".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "查询串",
            ),
            (
                ModelSettings {
                    base_url: "https://api.example.test/v1?".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "查询串",
            ),
            (
                ModelSettings {
                    base_url: "https://api.example.test/v1#".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::BaseUrl,
                "片段",
            ),
            (
                ModelSettings {
                    model_id: "".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::ModelId,
                "不能为空",
            ),
            (
                ModelSettings {
                    model_id: "model a".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::ModelId,
                "空白",
            ),
            (
                ModelSettings {
                    credential_name: "open design".into(),
                    ..trimmed()
                },
                None,
                ModelSettingsField::CredentialName,
                "字母",
            ),
            (
                trimmed(),
                Some(""),
                ModelSettingsField::Credential,
                "不能为空",
            ),
            (
                trimmed(),
                Some("sk-synthetic\nsecret"),
                ModelSettingsField::Credential,
                "空白或控制字符",
            ),
        ];
        for (settings, credential, field, expected) in cases {
            let fx = fx();

            let reason = not_saved(
                fx.config
                    .save(settings.clone(), credential.map(str::to_owned)),
            );

            assert!(
                matches!(&reason, NotSavedReason::Invalid { field: f, detail } if *f == field && detail.contains(expected)),
                "{settings:?} {credential:?}: {reason:?}"
            );
            fx.nothing_changed();
        }
    }

    #[test]
    fn a_credential_name_may_have_64_characters_but_not_65() {
        let fx = fx();
        let longest = "k".repeat(64);

        let view = saved_view(fx.config.save(
            ModelSettings {
                credential_name: longest.clone(),
                ..trimmed()
            },
            Some(SECRET.into()),
        ));
        let reason = not_saved(fx.config.save(
            ModelSettings {
                credential_name: "k".repeat(65),
                ..trimmed()
            },
            None,
        ));

        assert_eq!(view.saved.unwrap().settings.credential_name, longest);
        assert!(
            matches!(
                &reason,
                NotSavedReason::Invalid {
                    field: ModelSettingsField::CredentialName,
                    ..
                }
            ),
            "{reason:?}"
        );
    }

    #[test]
    fn plain_http_is_accepted_only_for_a_loopback_address() {
        for base_url in [
            "http://127.0.0.1:9/v1",
            "http://localhost:9/v1",
            "http://[::1]:9/v1",
        ] {
            let fx = fx();

            let view = saved_view(fx.config.save(
                ModelSettings {
                    base_url: base_url.into(),
                    ..trimmed()
                },
                Some(SECRET.into()),
            ));

            assert_eq!(view.saved.unwrap().settings.base_url, base_url);
        }
    }

    /// 票 70：保存的修订不必重启，新 Run 此刻就会选用它；停用之后此刻不能选用。
    #[test]
    fn a_saved_revision_is_what_new_runs_select_without_restarting() {
        let fx = fx();

        let view = saved_view(fx.config.save(input(), Some(SECRET.into())));

        let revision = view.saved.as_ref().unwrap().revision;
        let ActiveModel::Ready { source, service } = &view.active else {
            panic!("the saved revision is selected: {:?}", view.active)
        };
        assert_eq!(
            source,
            &ModelSource::Settings {
                revision: Some(revision)
            }
        );
        assert_eq!(
            (service.base_url.as_str(), service.model_id.as_str()),
            ("https://api.example.test/v1", "model-a")
        );
        fx.store
            .lock()
            .unwrap()
            .change_model_service(durio_protocol::app::ModelServiceChange::Disable)
            .unwrap()
            .unwrap();
        let ActiveModel::Unusable { reason, .. } = fx.config.view().unwrap().active else {
            panic!("a disabled service is not selected")
        };
        assert!(reason.contains("已停用"), "{reason}");
    }

    /// 票 82：本票之前存下的带查询串的修订不迁移。新 Run 不选用它并说明地址无效；设置页仍能读出它，
    /// 改成合法地址后可用。旧凭证没有记下适用的用途，改地址时要重新提交凭证。
    #[test]
    fn a_revision_saved_with_a_query_is_unusable_but_can_be_read_and_corrected() {
        let fx = fx();
        let legacy = ModelSettings {
            base_url: "https://api.example.test/v1?k=1".into(),
            ..trimmed()
        };
        fx.store
            .lock()
            .unwrap()
            .save_model_settings(&legacy)
            .unwrap();
        fx.credentials.set(SERVICE, "opendesign", Ok(SECRET));

        let view = fx.config.view().unwrap();

        assert_eq!(view.saved.unwrap().settings, legacy);
        let ActiveModel::Unusable { reason, .. } = view.active else {
            panic!("a revision with a query is not selected: {:?}", view.active)
        };
        assert!(reason.contains("地址无效"), "{reason}");
        assert!(
            matches!(
                not_saved(fx.config.save(input(), None)),
                NotSavedReason::Invalid {
                    field: ModelSettingsField::Credential,
                    ..
                }
            ),
            "the legacy credential has no purpose for the corrected address"
        );
        let corrected = saved_view(fx.config.save(input(), Some(SECRET.into())));
        assert_eq!(corrected.saved.unwrap().settings, trimmed());
        assert!(
            matches!(corrected.active, ActiveModel::Ready { .. }),
            "{:?}",
            corrected.active
        );
    }
}
