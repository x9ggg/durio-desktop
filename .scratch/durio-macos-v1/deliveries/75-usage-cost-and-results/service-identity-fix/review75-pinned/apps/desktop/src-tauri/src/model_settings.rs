//! 模型服务设置（票 69）：查看与保存单路径模型服务的非秘密设置和命名凭证引用。
//!
//! - 设置每次保存追加一个修订；凭证随保存写入登录钥匙串（④ 凭证库接缝），核心库只记引用名。
//! - 新 Run 选用哪个服务在每次受理时确定（[`crate::model_service::select`]，票 70）：保存的修订立即供之后的 Run 使用，
//!   进行中的 Run 保持受理时的选择；界面看到的「新 Run 会选用」也是此刻的结果。
//! - 界面读到的凭证状态是此刻读取钥匙串的结果；秘密不交给界面。

use std::sync::{Arc, Mutex};

use durio_platform::CredentialFailure;
use durio_protocol::app::{
    CredentialState, ModelSettings, ModelSettingsField, ModelSettingsView, NotSavedReason,
    SaveModelSettings, SavedModelSettings,
};

use crate::model_service::{ModelSources, carrying, credential_problem, field_name, select};
use crate::store::CoreStore;

pub struct ModelConfig {
    store: Arc<Mutex<CoreStore>>,
    sources: Arc<ModelSources>,
}

impl ModelConfig {
    pub fn new(store: Arc<Mutex<CoreStore>>, sources: Arc<ModelSources>) -> Self {
        Self { store, sources }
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
            Some(saved) => match self.read(&saved.settings.credential_name) {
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

    fn read(&self, name: &str) -> Result<String, CredentialFailure> {
        self.sources
            .credentials
            .read(&self.sources.keychain_service, name)
    }

    /// 保存一个设置修订；`credential` 非空时先写入钥匙串（引用名为设置里的命名凭证）。
    /// 核对全部通过之前什么都不写；钥匙串写入失败时核心库不变。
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
        let settings = validate(settings)?;
        if let Some(secret) = &credential {
            check_token(ModelSettingsField::Credential, secret)?;
        }
        // 新提交的凭证，或没有提交时钥匙串里此引用名下已有的凭证，都不能出现在非秘密设置里。
        let secret = credential
            .clone()
            .or_else(|| self.read(&settings.credential_name).ok());
        if let Some(field) = secret.and_then(|secret| carrying(&settings, &secret)) {
            return Err(NotSavedReason::CarriesCredential { field });
        }
        if let Some(secret) = &credential {
            self.sources
                .credentials
                .write(
                    &self.sources.keychain_service,
                    &settings.credential_name,
                    secret,
                )
                .map_err(|failure| NotSavedReason::Keychain {
                    problem: credential_problem(failure),
                })?;
        }
        let store_failed = |detail: String| NotSavedReason::Store {
            detail,
            credential_written: credential.is_some(),
        };
        CoreStore::lock(&self.store)
            .map_err(store_failed)?
            .save_model_settings(&settings)
            .map_err(|e| store_failed(e.to_string()))
    }
}

fn invalid(field: ModelSettingsField, detail: impl Into<String>) -> NotSavedReason {
    NotSavedReason::Invalid {
        field,
        detail: detail.into(),
    }
}

/// 核对并规整用户提交的设置（去掉首尾空白）。
fn validate(settings: ModelSettings) -> Result<ModelSettings, NotSavedReason> {
    let settings = ModelSettings {
        label: settings.label.trim().to_owned(),
        base_url: settings.base_url.trim().to_owned(),
        model_id: settings.model_id.trim().to_owned(),
        credential_name: settings.credential_name.trim().to_owned(),
    };
    check_label(&settings.label)?;
    check_base_url(&settings.base_url)?;
    check_token(ModelSettingsField::ModelId, &settings.model_id)?;
    check_credential_name(&settings.credential_name)?;
    Ok(settings)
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
fn check_base_url(base_url: &str) -> Result<(), NotSavedReason> {
    let field = ModelSettingsField::BaseUrl;
    let url = reqwest::Url::parse(base_url)
        .map_err(|e| invalid(field, format!("不是有效的地址：{e}")))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(invalid(
            field,
            "地址不能带用户名或密码；凭证只经命名引用保存在钥匙串中",
        ));
    }
    match url.scheme() {
        "https" => Ok(()),
        "http" if loopback(&url) => Ok(()),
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
        let sources = ModelSources {
            environment: Box::new(|_| None),
            credentials: credentials.clone(),
            keychain_service: SERVICE.into(),
        };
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

        assert_eq!(
            fx.credentials.stored(SERVICE, "opendesign").as_deref(),
            Some(SECRET)
        );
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
        let cases: [(ModelSettings, Option<&str>, ModelSettingsField, &str); 12] = [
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
}
