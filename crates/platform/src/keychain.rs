//! ④ 凭证库的 macOS 实现：登录钥匙串（file-based）中的 generic password。
//! 不设 `kSecUseDataProtectionKeychain`：Tier A 没有 Team ID，不用 data protection keychain（票 32）。

use security_framework::passwords::{PasswordOptions, generic_password, set_generic_password};

use crate::{CredentialFailure, CredentialStore};

pub(crate) struct LoginKeychain;

impl CredentialStore for LoginKeychain {
    fn read(&self, service: &str, account: &str) -> Result<String, CredentialFailure> {
        let bytes = generic_password(PasswordOptions::new_generic_password(service, account))
            .map_err(|e| failure(e.code()))?;
        String::from_utf8(bytes).map_err(|_| CredentialFailure::NotText)
    }

    fn write(&self, service: &str, account: &str, secret: &str) -> Result<(), CredentialFailure> {
        set_generic_password(service, account, secret.as_bytes()).map_err(|e| failure(e.code()))
    }
}

/// 把钥匙串调用的 OSStatus 归入失败原因（数值见 Security.framework 的 `SecBase.h`）。
fn failure(code: i32) -> CredentialFailure {
    match code {
        // errSecItemNotFound
        -25300 => CredentialFailure::Missing,
        // errSecUserCanceled、errSecWrPerm、errSecAuthFailed、errSecMissingEntitlement
        -128 | -61 | -25293 | -34018 => CredentialFailure::Denied { code },
        // errSecNotAvailable、errSecReadOnly、errSecNoSuchKeychain、errSecInvalidKeychain、
        // errSecNoDefaultKeychain、errSecInteractionNotAllowed、errSecInteractionRequired
        -25291 | -25292 | -25294 | -25295 | -25307 | -25308 | -25315 => {
            CredentialFailure::Unavailable { code }
        }
        _ => CredentialFailure::Failed { code },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_item_is_reported_as_missing() {
        // errSecItemNotFound
        assert_eq!(failure(-25300), CredentialFailure::Missing);
    }

    #[test]
    fn a_cancelled_or_refused_access_is_a_denial_with_its_status_kept() {
        // errSecUserCanceled、errSecAuthFailed、errSecWrPerm、errSecMissingEntitlement
        for code in [-128, -25293, -61, -34018] {
            assert_eq!(failure(code), CredentialFailure::Denied { code }, "{code}");
        }
    }

    #[test]
    fn a_keychain_that_cannot_be_used_is_unavailable_with_its_status_kept() {
        // errSecNotAvailable、errSecReadOnly、errSecNoSuchKeychain、errSecInvalidKeychain、
        // errSecNoDefaultKeychain、errSecInteractionNotAllowed（已锁定且不能交互）、errSecInteractionRequired
        for code in [-25291, -25292, -25294, -25295, -25307, -25308, -25315] {
            assert_eq!(
                failure(code),
                CredentialFailure::Unavailable { code },
                "{code}"
            );
        }
    }

    #[test]
    fn any_other_status_is_kept_as_an_unclassified_failure() {
        for code in [-25299, -50, 1] {
            assert_eq!(failure(code), CredentialFailure::Failed { code }, "{code}");
        }
    }
}
