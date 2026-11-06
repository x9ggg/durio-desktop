//! ④ 凭证库的 macOS 实现：登录钥匙串（file-based）中的 generic password。
//! 不设 `kSecUseDataProtectionKeychain`：Tier A 没有 Team ID，不用 data protection keychain（票 32）。

use std::path::PathBuf;
use std::ptr;

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::data::CFData;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};
use security_framework::os::macos::keychain::SecKeychain;
use security_framework_sys::base::{errSecDuplicateItem, errSecSuccess};
use security_framework_sys::item::{
    kSecAttrAccount, kSecAttrService, kSecClass, kSecClassGenericPassword, kSecMatchSearchList,
    kSecReturnData, kSecUseKeychain, kSecValueData,
};
use security_framework_sys::keychain_item::{SecItemAdd, SecItemCopyMatching, SecItemUpdate};

use crate::macos::MacOs;
use crate::{CredentialFailure, CredentialStore, Platform};

/// 登录钥匙串在账户钥匙串目录（[`Platform::credential_store`]）里的文件名。
const LOGIN_KEYCHAIN: &str = "login.keychain-db";

pub(crate) struct LoginKeychain;

impl CredentialStore for LoginKeychain {
    fn read(&self, service: &str, account: &str) -> Result<String, CredentialFailure> {
        let data = login_keychain()
            .and_then(|keychain| copy_data(&read_query(&keychain, service, account)))?;
        String::from_utf8(data).map_err(|_| CredentialFailure::NotText)
    }

    fn write(&self, service: &str, account: &str, secret: &str) -> Result<(), CredentialFailure> {
        let keychain = login_keychain()?;
        add_or_update(
            &keychain,
            service,
            account,
            &CFData::from_buffer(secret.as_bytes()),
        )
    }
}

/// 按查询读出一项的值。
fn copy_data(query: &CFDictionary<CFString, CFType>) -> Result<Vec<u8>, CredentialFailure> {
    let mut found: CFTypeRef = ptr::null();
    // SAFETY: 查询字典在调用期间存活；成功时 found 是按 Copy 规则交回的一项 CFData（kSecReturnData）。
    unsafe {
        status(SecItemCopyMatching(query.as_concrete_TypeRef(), &mut found))?;
        Ok(CFData::wrap_under_create_rule(found.cast())
            .bytes()
            .to_vec())
    }
}

/// 在登录钥匙串文件里新建该项；已存在时只覆盖登录钥匙串文件里的那一项。
fn add_or_update(
    keychain: &SecKeychain,
    service: &str,
    account: &str,
    value: &CFData,
) -> Result<(), CredentialFailure> {
    let add = add_query(keychain, service, account, value);
    add_else_update(
        // SAFETY: 字典在调用期间存活；不要求交回结果。
        || unsafe { SecItemAdd(add.as_concrete_TypeRef(), ptr::null_mut()) },
        || {
            let update = CFDictionary::from_CFType_pairs(&[(
                key(&raw const kSecValueData),
                value.as_CFType(),
            )]);
            let existing = item_query(keychain, service, account);
            // SAFETY: 两个字典在调用期间存活。
            unsafe { SecItemUpdate(existing.as_concrete_TypeRef(), update.as_concrete_TypeRef()) }
        },
    )
}

/// 先新建；只有「已有同名项」时才改为覆盖，其余状态原样作为写入结果。
fn add_else_update(
    add: impl FnOnce() -> i32,
    update: impl FnOnce() -> i32,
) -> Result<(), CredentialFailure> {
    let added = add();
    if added != errSecDuplicateItem {
        return status(added);
    }
    status(update())
}

/// 当前用户的登录钥匙串文件：账户记录里的主目录（不随 `HOME` 变）下钥匙串目录中的 `login.keychain-db`。
fn login_keychain_path() -> std::io::Result<PathBuf> {
    Ok(MacOs
        .credential_store(&MacOs.user_home()?)
        .join(LOGIN_KEYCHAIN))
}

/// 打开登录钥匙串的引用（不读写内容）。找不到账户主目录时按 errSecNoSuchKeychain 报不可用；
/// 文件不存在时由之后的调用报同一状态。
fn login_keychain() -> Result<SecKeychain, CredentialFailure> {
    open_login_keychain(login_keychain_path())
}

fn open_login_keychain(path: std::io::Result<PathBuf>) -> Result<SecKeychain, CredentialFailure> {
    // errSecNoSuchKeychain
    let path = path.map_err(|_| CredentialFailure::Unavailable { code: -25294 })?;
    SecKeychain::open(path).map_err(|e| failure(e.code()))
}

/// Security.framework 导出的常量键（以 `&raw const` 传入外部静态量的地址）。
fn key(name: *const CFStringRef) -> CFString {
    // SAFETY: 指向 Security.framework 导出的常量，加载后一直有效。
    unsafe { CFString::wrap_under_get_rule(*name) }
}

/// service＋account 的 generic password。
fn item(service: &str, account: &str) -> Vec<(CFString, CFType)> {
    vec![
        (
            key(&raw const kSecClass),
            key(&raw const kSecClassGenericPassword).into_CFType(),
        ),
        (
            key(&raw const kSecAttrService),
            CFString::new(service).into_CFType(),
        ),
        (
            key(&raw const kSecAttrAccount),
            CFString::new(account).into_CFType(),
        ),
    ]
}

/// 只在登录钥匙串文件里定位已有的一项（覆盖时用）：不经默认搜索列表，不会改到别的钥匙串里的同名项。
fn item_query(
    keychain: &SecKeychain,
    service: &str,
    account: &str,
) -> CFDictionary<CFString, CFType> {
    CFDictionary::from_CFType_pairs(&in_only(keychain, item(service, account)))
}

/// 只从登录钥匙串文件里读出一项的值（默认只取一项）。
fn read_query(
    keychain: &SecKeychain,
    service: &str,
    account: &str,
) -> CFDictionary<CFString, CFType> {
    let mut query = in_only(keychain, item(service, account));
    query.push((
        key(&raw const kSecReturnData),
        CFBoolean::true_value().into_CFType(),
    ));
    CFDictionary::from_CFType_pairs(&query)
}

/// 在登录钥匙串文件里新建一项，而不是写进默认钥匙串。
fn add_query(
    keychain: &SecKeychain,
    service: &str,
    account: &str,
    value: &CFData,
) -> CFDictionary<CFString, CFType> {
    let mut query = item(service, account);
    query.push((key(&raw const kSecUseKeychain), keychain.as_CFType()));
    query.push((key(&raw const kSecValueData), value.as_CFType()));
    CFDictionary::from_CFType_pairs(&query)
}

/// 把搜索范围限定为 `keychain` 这一个钥匙串文件（`kSecMatchSearchList`）。
fn in_only(keychain: &SecKeychain, mut query: Vec<(CFString, CFType)>) -> Vec<(CFString, CFType)> {
    let list = CFArray::from_CFTypes(std::slice::from_ref(keychain));
    query.push((key(&raw const kSecMatchSearchList), list.into_CFType()));
    query
}

fn status(code: i32) -> Result<(), CredentialFailure> {
    if code == errSecSuccess {
        Ok(())
    } else {
        Err(failure(code))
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

    /// 指向临时目录里并不存在的钥匙串文件：只建引用，不读写任何真实钥匙串。
    fn stand_in_keychain() -> (tempfile::TempDir, SecKeychain) {
        let dir = tempfile::tempdir().unwrap();
        let keychain = SecKeychain::open(dir.path().join(LOGIN_KEYCHAIN)).unwrap();
        (dir, keychain)
    }

    /// 查询字典里的键（Security.framework 的常量字符串值），排序后比较。
    fn keys(query: &CFDictionary<CFString, CFType>) -> Vec<String> {
        let (keys, _) = query.get_keys_and_values();
        // SAFETY: 键都是本模块放进去的 CFString，字典存活期间有效。
        let mut keys: Vec<String> = keys
            .into_iter()
            .map(|k| unsafe { CFString::wrap_under_get_rule(k.cast()) }.to_string())
            .collect();
        keys.sort();
        keys
    }

    fn names(constants: &[*const CFStringRef]) -> Vec<String> {
        let mut names: Vec<String> = constants.iter().map(|&c| key(c).to_string()).collect();
        names.sort();
        names
    }

    fn only(keychain: &SecKeychain) -> CFType {
        CFArray::from_CFTypes(std::slice::from_ref(keychain)).into_CFType()
    }

    #[test]
    fn a_read_looks_only_in_the_login_keychain_file() {
        let (_dir, keychain) = stand_in_keychain();
        let query = read_query(&keychain, "svc", "acct");
        assert_eq!(
            keys(&query),
            names(&[
                &raw const kSecClass,
                &raw const kSecAttrService,
                &raw const kSecAttrAccount,
                &raw const kSecMatchSearchList,
                &raw const kSecReturnData
            ]),
            "只按 service／account 找，搜索范围只有登录钥匙串文件，不加 data protection 标志"
        );
        assert!(*query.get(key(&raw const kSecMatchSearchList)) == only(&keychain));
    }

    #[test]
    fn an_existing_item_is_updated_only_in_the_login_keychain_file() {
        let (_dir, keychain) = stand_in_keychain();
        let query = item_query(&keychain, "svc", "acct");
        assert_eq!(
            keys(&query),
            names(&[
                &raw const kSecClass,
                &raw const kSecAttrService,
                &raw const kSecAttrAccount,
                &raw const kSecMatchSearchList
            ])
        );
        assert!(*query.get(key(&raw const kSecMatchSearchList)) == only(&keychain));
    }

    #[test]
    fn a_new_item_is_added_to_the_login_keychain_file() {
        let (_dir, keychain) = stand_in_keychain();
        let value = CFData::from_buffer(b"synthetic");
        let query = add_query(&keychain, "svc", "acct", &value);
        assert_eq!(
            keys(&query),
            names(&[
                &raw const kSecClass,
                &raw const kSecAttrService,
                &raw const kSecAttrAccount,
                &raw const kSecUseKeychain,
                &raw const kSecValueData
            ]),
            "新项写进登录钥匙串文件，而不是默认钥匙串"
        );
        assert!(*query.get(key(&raw const kSecUseKeychain)) == keychain.as_CFType());
    }

    #[test]
    fn the_login_keychain_is_the_login_file_in_the_account_keychain_folder() {
        let home = MacOs.user_home().unwrap();
        assert_eq!(
            login_keychain_path().unwrap(),
            home.join("Library/Keychains/login.keychain-db")
        );
    }

    #[test]
    fn an_item_that_already_exists_is_overwritten_and_the_overwrite_decides_the_result() {
        // errSecDuplicateItem
        let mut updated = false;
        let result = add_else_update(
            || -25299,
            || {
                updated = true;
                0
            },
        );
        assert_eq!(result, Ok(()));
        assert!(updated, "已有同名项时要改为覆盖");
        // errSecAuthFailed
        assert_eq!(
            add_else_update(|| -25299, || -25293),
            Err(CredentialFailure::Denied { code: -25293 }),
            "覆盖被拒时报覆盖的状态"
        );
    }

    #[test]
    fn any_other_add_result_is_the_write_result_without_an_overwrite() {
        // 成功、errSecAuthFailed、errSecInteractionNotAllowed
        for (added, expected) in [
            (0, Ok(())),
            (-25293, Err(CredentialFailure::Denied { code: -25293 })),
            (-25308, Err(CredentialFailure::Unavailable { code: -25308 })),
        ] {
            let mut updated = false;
            let result = add_else_update(
                || added,
                || {
                    updated = true;
                    0
                },
            );
            assert_eq!(result, expected, "{added}");
            assert!(!updated, "{added}：不是「已有同名项」时不覆盖");
        }
    }

    #[test]
    fn without_an_account_home_the_login_keychain_is_unavailable_as_no_such_keychain() {
        let missing = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert_eq!(
            open_login_keychain(Err(missing)).err(),
            // errSecNoSuchKeychain
            Some(CredentialFailure::Unavailable { code: -25294 })
        );
    }

    #[test]
    fn only_success_is_ok_and_any_other_status_is_classified() {
        assert_eq!(status(0), Ok(()));
        // errSecItemNotFound
        assert_eq!(status(-25300), Err(CredentialFailure::Missing));
    }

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
