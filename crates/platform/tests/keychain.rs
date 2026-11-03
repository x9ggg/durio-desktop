//! ④ 凭证库接缝在真实登录钥匙串上的读写（票 69）。会在当前用户的登录钥匙串里新建、覆盖并删除一项
//! 合成凭证，须获授权后手动运行（见交付目录 `keychain-acceptance/`）：
//!
//! ```sh
//! DURIO_KEYCHAIN_PROBE=authorized cargo test -p durio-platform --test keychain -- --ignored --test-threads 1
//! ```
//!
//! 只用专门的 service／账户名，不碰 durio 产品的 `….model-service` 项；值是合成的。

use durio_platform::{CredentialFailure, CredentialStore};

const SERVICE: &str = "app.durio.desktop.dev.keychain-probe-69";
const ACCOUNT: &str = "durio-probe";
const FIRST: &str = "durio-synthetic-probe-value-1";
const SECOND: &str = "durio-synthetic-probe-value-2";

/// 无论断言是否通过都删除探测项（只删本测试建的那一项）。
struct Cleanup;

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = security_framework::passwords::delete_generic_password(SERVICE, ACCOUNT);
    }
}

#[test]
#[ignore = "读写真实登录钥匙串，须授权后手动运行"]
fn the_login_keychain_keeps_what_the_seam_writes_and_reports_a_missing_item() {
    assert_eq!(
        std::env::var("DURIO_KEYCHAIN_PROBE").as_deref(),
        Ok("authorized"),
        "未获授权：不访问真实钥匙串"
    );
    let keychain = durio_platform::login_keychain();
    assert_eq!(
        keychain.read(SERVICE, ACCOUNT),
        Err(CredentialFailure::Missing),
        "探测项已存在：停止，先人工核对它的来源（本测试不覆盖、不删除不是自己建的项）"
    );
    let _cleanup = Cleanup;

    keychain.write(SERVICE, ACCOUNT, FIRST).unwrap();
    assert_eq!(keychain.read(SERVICE, ACCOUNT).as_deref(), Ok(FIRST));
    keychain.write(SERVICE, ACCOUNT, SECOND).unwrap();
    assert_eq!(keychain.read(SERVICE, ACCOUNT).as_deref(), Ok(SECOND));

    security_framework::passwords::delete_generic_password(SERVICE, ACCOUNT).unwrap();
    assert_eq!(
        keychain.read(SERVICE, ACCOUNT),
        Err(CredentialFailure::Missing)
    );
}
