//! 声明资源的解析、禁区、覆盖、对象核对与规则重验。

use std::path::{Path, PathBuf};

use super::*;

struct Fx {
    _dir: tempfile::TempDir,
    root: PathBuf,
    workspace: PathBuf,
    outside: PathBuf,
    denied: PathBuf,
}

/// `<root>/ws` 为 Workspace，`<root>/outside` 在它之外，`<root>/control` 是禁区。
fn fx() -> Fx {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for sub in ["ws", "outside/inner", "control"] {
        std::fs::create_dir_all(root.join(sub)).unwrap();
    }
    std::fs::write(root.join("outside/file.txt"), "x").unwrap();
    Fx {
        workspace: root.join("ws"),
        outside: root.join("outside"),
        denied: root.join("control"),
        root,
        _dir: dir,
    }
}

impl Fx {
    fn denied(&self) -> Vec<String> {
        vec![text(&self.denied)]
    }

    fn resolve(&self, path: &str, action: AccessAction) -> Result<Vec<Resource>, String> {
        let requested = [RequestedAccess {
            path: path.into(),
            action,
        }];
        resolve(&requested, &self.workspace, &self.denied())
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn grant(read_write: &[&Path], read_only: &[&Path]) -> ExecutionGrant {
    let texts = |paths: &[&Path]| paths.iter().map(|p| text(p)).collect();
    ExecutionGrant {
        read_write: texts(read_write),
        read_only: texts(read_only),
        home: "/nonexistent-home".into(),
        denied: vec![],
        mach_services: vec![],
        listen: vec![],
    }
}

#[test]
fn a_declared_path_resolves_from_the_workspace_to_its_real_location_and_object() {
    let fx = fx();
    std::os::unix::fs::symlink(&fx.outside, fx.root.join("alias")).unwrap();

    let [relative] = &fx.resolve("../outside", AccessAction::Write).unwrap()[..] else {
        panic!("one resource");
    };
    assert_eq!(relative.requested, "../outside");
    assert_eq!(relative.resolved, text(&fx.outside));
    assert_eq!(relative.action, AccessAction::Write);
    assert!(!relative.identity.is_empty());

    let [linked] = &fx
        .resolve(&text(&fx.root.join("alias")), AccessAction::Read)
        .unwrap()[..]
    else {
        panic!("one resource");
    };
    assert_eq!(
        linked.resolved,
        text(&fx.outside),
        "a link resolves to what it points at"
    );
    assert_eq!(
        linked.identity, relative.identity,
        "the same object either way"
    );
    let [file] = &fx
        .resolve("../outside/file.txt", AccessAction::Read)
        .unwrap()[..]
    else {
        panic!("one resource");
    };
    assert_ne!(file.identity, relative.identity, "each object has its own");
}

#[test]
fn a_path_that_is_missing_or_overlaps_a_denied_zone_is_refused_without_an_approval() {
    let fx = fx();
    let missing = fx.resolve("../nowhere", AccessAction::Read).unwrap_err();
    assert!(missing.contains("../nowhere"), "{missing}");

    for overlapping in [
        text(&fx.denied),
        text(&fx.denied.join(".")),
        "../control".into(),
        text(&fx.root),
        "/".into(),
    ] {
        let why = fx.resolve(&overlapping, AccessAction::Read).unwrap_err();
        assert!(why.contains("禁区"), "{overlapping}: {why}");
    }
    std::fs::create_dir(fx.denied.join("sub")).unwrap();
    assert!(
        fx.resolve("../control/sub", AccessAction::Write)
            .unwrap_err()
            .contains("禁区"),
        "inside a denied zone"
    );
    assert!(
        fx.resolve("../controlled", AccessAction::Read).is_err(),
        "missing, not a prefix match"
    );
    std::fs::create_dir(fx.root.join("controlled")).unwrap();
    assert!(
        fx.resolve("../controlled", AccessAction::Read).is_ok(),
        "a sibling whose name only starts like a denied zone is not inside it"
    );
}

#[test]
fn an_object_replaced_or_a_path_redirected_after_resolution_is_no_longer_the_same() {
    let fx = fx();
    let [resource] = &fx.resolve("../outside", AccessAction::Write).unwrap()[..] else {
        panic!("one resource");
    };
    assert!(still_same(resource, &fx.workspace));

    // 原路径上换成另一个目录：路径相同，对象不同。
    std::fs::rename(&fx.outside, fx.root.join("moved")).unwrap();
    std::fs::create_dir(&fx.outside).unwrap();
    assert!(!still_same(resource, &fx.workspace), "replaced");

    // 原路径换成指向别处的链接。
    std::fs::remove_dir(&fx.outside).unwrap();
    std::os::unix::fs::symlink(fx.root.join("moved"), &fx.outside).unwrap();
    assert!(!still_same(resource, &fx.workspace), "redirected");

    std::fs::remove_file(&fx.outside).unwrap();
    assert!(!still_same(resource, &fx.workspace), "gone");
}

#[test]
fn write_is_covered_only_by_a_writable_root_and_read_by_either() {
    let fx = fx();
    let resource = |path: &str, action| fx.resolve(path, action).unwrap().remove(0);
    let write = resource("../outside/inner", AccessAction::Write);
    let read = resource("../outside/inner", AccessAction::Read);

    assert!(covered(&grant(&[&fx.outside], &[]), &write));
    assert!(covered(&grant(&[&fx.outside], &[]), &read));
    assert!(!covered(&grant(&[], &[&fx.outside]), &write));
    assert!(covered(&grant(&[], &[&fx.outside]), &read));
    assert!(
        !covered(&grant(&[&fx.outside.join("inner/deeper")], &[]), &read),
        "a root below the resource does not cover it"
    );
    assert!(
        !covered(&grant(&[&fx.root.join("out")], &[]), &read),
        "a root that is only a string prefix does not cover it"
    );

    let mut extended = grant(&[&fx.workspace], &[]);
    extend(&mut extended, &write.resolved, AccessAction::Write);
    extend(
        &mut extended,
        &text(&fx.root.join("ro")),
        AccessAction::Read,
    );
    assert_eq!(
        extended.read_write,
        [text(&fx.workspace), text(&fx.outside.join("inner"))]
    );
    assert_eq!(extended.read_only, [text(&fx.root.join("ro"))]);
}

#[test]
fn a_saved_rule_applies_only_while_its_path_still_resolves_to_itself_outside_denied_zones() {
    let fx = fx();
    let saved = text(&fx.outside);
    assert_eq!(rule_problem(&saved, &fx.denied()), None);

    let overlapping = rule_problem(&text(&fx.root), &fx.denied()).unwrap();
    assert!(overlapping.contains("禁区"), "{overlapping}");

    std::fs::rename(&fx.outside, fx.root.join("moved")).unwrap();
    let missing = rule_problem(&saved, &fx.denied()).unwrap();
    assert!(!missing.is_empty());

    std::os::unix::fs::symlink(fx.root.join("moved"), &fx.outside).unwrap();
    let redirected = rule_problem(&saved, &fx.denied()).unwrap();
    assert!(
        redirected.contains(&text(&fx.root.join("moved"))),
        "{redirected}"
    );
}

/// 票 65：监听例外的资源是一个 loopback 端口（`localhost:<端口>`），不是路径：解析不碰文件系统，对象就是端口本身，
/// 只由放行了同一端口的授权覆盖；加入授权只放行该端口；保存的规则按端口重验。读写声明不会因此得到监听。
#[test]
fn a_listen_exception_is_one_loopback_port_covered_and_widened_only_by_that_port() {
    let fx = fx();
    let [resource] = fx
        .resolve("localhost:4173", AccessAction::Listen)
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(resource.requested, "localhost:4173");
    assert_eq!(resource.resolved, "localhost:4173");
    assert_eq!(resource.action, AccessAction::Listen);
    assert!(still_same(&resource, &fx.workspace));
    for wrong in [
        "localhost:0",
        "localhost:65536",
        "localhost:x",
        "0.0.0.0:4173",
        "4173",
    ] {
        let refused = fx.resolve(wrong, AccessAction::Listen).unwrap_err();
        assert!(refused.contains(wrong), "{wrong}: {refused}");
    }
    for edge in ["localhost:1", "localhost:65535"] {
        assert!(fx.resolve(edge, AccessAction::Listen).is_ok(), "{edge}");
    }

    let mut granted = grant(&[&fx.root], &[&fx.root]);
    assert!(!covered(&granted, &resource), "paths never cover a port");
    granted.listen = vec![4174];
    assert!(!covered(&granted, &resource), "another port");
    extend(&mut granted, "localhost:4173", AccessAction::Listen);
    assert_eq!(granted.listen, [4174, 4173]);
    assert_eq!(granted.read_write, [text(&fx.root)]);
    assert_eq!(granted.read_only, [text(&fx.root)]);
    assert!(covered(&granted, &resource));

    let mut paths = grant(&[], &[]);
    extend(&mut paths, &text(&fx.outside), AccessAction::Write);
    assert!(paths.listen.is_empty(), "a write gives no listen");

    assert_eq!(rule_problem("localhost:4173", &fx.denied()), None);
    assert!(rule_problem("localhost:0", &fx.denied()).is_some());
}
