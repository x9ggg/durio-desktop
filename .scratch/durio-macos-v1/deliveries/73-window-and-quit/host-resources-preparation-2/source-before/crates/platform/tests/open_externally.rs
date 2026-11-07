//! ① 交给系统打开或在访达中显示（票 50）。成功路径会真的打开应用或访达窗口，只在实机核对中观察；
//! 这里只核对系统拒绝时如实报告失败，不当作已打开。

use std::path::Path;

use durio_platform::Platform;

#[test]
fn a_path_the_system_cannot_open_or_reveal_is_reported_as_a_failure() {
    let missing = tempfile::tempdir()
        .unwrap()
        .path()
        .join("never-created.bin");
    for reveal in [false, true] {
        let outcome = durio_platform::current().open_externally(Path::new(&missing), reveal);
        let error = outcome.expect_err("a missing file is neither opened nor revealed");
        assert!(error.to_string().contains("/usr/bin/open"), "{error}");
    }
}
