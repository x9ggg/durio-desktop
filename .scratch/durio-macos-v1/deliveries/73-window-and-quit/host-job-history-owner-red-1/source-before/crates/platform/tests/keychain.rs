//! ④ 凭证库接缝在真实登录钥匙串上的读写（票 69）。会在当前用户的登录钥匙串文件里新建、覆盖并删除一项
//! 合成凭证，须获授权后经 `scripts/keychain-acceptance/run-seam-probe.sh` 运行固定的测试二进制
//! （计划见交付目录 `keychain-acceptance/README.md`）。
//!
//! 只用专门的 service／账户名，不碰 durio 产品的 `….model-service` 项；值是合成的，断言与输出都不打印值。
//! 只删除本测试确认由自己新建的那一项：写入失败（结果未知）时不删除，交给脚本核对与人工处理。

use durio_platform::{CredentialFailure, CredentialStore, Platform};
use security_framework::item::{ItemClass, ItemSearchOptions};
use security_framework::os::macos::keychain::SecKeychain;

const SERVICE: &str = "app.durio.desktop.dev.keychain-probe-69";
const ACCOUNT: &str = "durio-probe";
const FIRST: &str = "durio-synthetic-probe-value-1";
const SECOND: &str = "durio-synthetic-probe-value-2";

/// 只在登录钥匙串文件里找探测项（独立于接缝的查询构造）。
fn probe_in(login: &SecKeychain) -> ItemSearchOptions {
    let mut options = ItemSearchOptions::new();
    options
        .keychains(std::slice::from_ref(login))
        .class(ItemClass::generic_password())
        .service(SERVICE)
        .account(ACCOUNT);
    options
}

/// 本测试已确认新建的探测项。断言失败时删除它并把结果写到 stderr；正常结束前由测试自己删除。
struct Created<'a>(&'a SecKeychain);

impl Drop for Created<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let deleted = probe_in(self.0).delete().map_err(|e| e.code());
            eprintln!("CLEANUP_AFTER_FAILURE {SERVICE}/{ACCOUNT}: {deleted:?}");
        }
    }
}

#[test]
#[ignore = "读写真实登录钥匙串，须授权后经 run-seam-probe.sh 运行"]
fn the_login_keychain_keeps_what_the_seam_writes_and_reports_a_missing_item() {
    assert_eq!(
        std::env::var("DURIO_KEYCHAIN_PROBE").as_deref(),
        Ok("authorized"),
        "未获授权：不访问真实钥匙串"
    );
    let platform = durio_platform::current();
    let path = platform
        .credential_store(&platform.user_home().unwrap())
        .join("login.keychain-db");
    println!("LOGIN_KEYCHAIN {}", path.display());
    let login = SecKeychain::open(&path).unwrap();
    let keychain = durio_platform::login_keychain();

    assert_eq!(
        keychain.read(SERVICE, ACCOUNT),
        Err(CredentialFailure::Missing),
        "探测项已存在或无法确认不存在：停止，先人工核对（本测试不覆盖、不删除不是自己建的项）"
    );
    if let Err(failure) = keychain.write(SERVICE, ACCOUNT, FIRST) {
        panic!("新建失败，结果未知，不删除：{failure:?}");
    }
    let created = Created(&login);
    println!("CREATED {SERVICE}/{ACCOUNT}");
    assert!(
        probe_in(&login)
            .load_attributes(true)
            .search()
            .is_ok_and(|found| found.len() == 1),
        "新建的探测项不在登录钥匙串文件里"
    );
    assert!(
        keychain.read(SERVICE, ACCOUNT).as_deref() == Ok(FIRST),
        "读回的不是第一次写入的合成值"
    );
    keychain.write(SERVICE, ACCOUNT, SECOND).unwrap();
    assert!(
        keychain.read(SERVICE, ACCOUNT).as_deref() == Ok(SECOND),
        "读回的不是覆盖后的合成值"
    );

    probe_in(created.0).delete().unwrap();
    println!("DELETED {SERVICE}/{ACCOUNT}");
    assert_eq!(
        keychain.read(SERVICE, ACCOUNT),
        Err(CredentialFailure::Missing)
    );
}
