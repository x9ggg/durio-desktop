//! P0 的显式模型服务配置（票 15：环境变量引用，只保存变量名，值只由宿主解析）。
//! 不做模型发现、路由或 fallback；缺少配置或凭证时明确报告，不暗换服务。

use durio_protocol::app::ModelServiceView;

pub const ENV_BASE_URL: &str = "DURIO_MODEL_BASE_URL";
pub const ENV_MODEL_ID: &str = "DURIO_MODEL_ID";
/// 存放上游凭证的环境变量的**名字**。
pub const ENV_CREDENTIAL_VAR: &str = "DURIO_MODEL_CREDENTIAL_ENV";
pub const ENV_LABEL: &str = "DURIO_MODEL_SERVICE";
const PROTOCOL: &str = "openai-responses";

/// 已解析的模型服务。凭证只在宿主内存中，经中继注入上游请求。
pub struct ModelService {
    pub view: ModelServiceView,
    credential: String,
}

impl ModelService {
    pub fn new(
        label: &str,
        base_url: &str,
        model_id: &str,
        credential_var: &str,
        credential: String,
    ) -> Self {
        Self {
            view: ModelServiceView {
                label: label.to_owned(),
                model_id: model_id.to_owned(),
                protocol: PROTOCOL.to_owned(),
                base_url: base_url.to_owned(),
                credential_source: format!("环境变量 {credential_var}"),
            },
            credential,
        }
    }

    pub fn credential(&self) -> &str {
        &self.credential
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
        Ok(Some(Self::new(
            &label,
            &base_url,
            &model_id,
            &credential_var,
            credential,
        )))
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
}
