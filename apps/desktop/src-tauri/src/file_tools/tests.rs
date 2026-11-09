//! 文件工具的命令在 `/bin/bash -c` 下的实际效果（边界本身由监督器与端到端测试核对）：参数原样、写入内容准确、
//! 核对失败不写、输出形状与上限。

use std::path::Path;

use super::*;
use crate::run_manager::sha256_hex as sha;

/// 以监督器同样的方式（`/bin/bash -c`）运行命令：退出码与合并的输出。
fn run(command: &str, cwd: &Path) -> (i32, String) {
    let out = std::process::Command::new("/bin/bash")
        .arg("-c")
        .arg(format!("exec 2>&1\n{command}"))
        .current_dir(cwd)
        .output()
        .unwrap();
    (
        out.status.code().unwrap(),
        String::from_utf8(out.stdout).unwrap(),
    )
}

fn ws() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    (dir, root)
}

fn at(root: &Path, rel: &str) -> String {
    root.join(rel).display().to_string()
}

fn read(path: String) -> FileOp {
    FileOp::Read { path }
}

fn write(path: String, content: &str) -> FileOp {
    FileOp::Write {
        path,
        content: content.into(),
    }
}

#[test]
fn a_read_gives_the_exact_content_and_a_missing_file_says_why() {
    let (_dir, root) = ws();
    std::fs::write(root.join("a.txt"), "line 1\n  'quoted' $HOME\n").unwrap();

    let (code, out) = run(&command(&read(at(&root, "a.txt")), None).unwrap(), &root);
    assert_eq!((code, out.as_str()), (0, "line 1\n  'quoted' $HOME\n"));

    let (code, out) = run(&command(&read(at(&root, "gone.txt")), None).unwrap(), &root);
    assert_ne!(code, 0);
    assert!(out.contains("No such file or directory"), "{out}");
}

#[test]
fn a_write_creates_missing_folders_and_writes_exactly_what_it_was_given() {
    let (_dir, root) = ws();
    let long = "y".repeat(10_000);
    for content in [
        "",
        "x",
        "日本語\n$(touch pwned) `id` 'q' \"d\"\n\n",
        long.as_str(),
    ] {
        let path = at(&root, "new/deep/file.txt");
        let (code, out) = run(
            &command(&write(path.clone(), content), None).unwrap(),
            &root,
        );
        assert_eq!((code, out.as_str()), (0, ""));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), content);
    }
    assert!(
        !root.join("pwned").exists(),
        "the content is data, not a command"
    );
}

#[test]
fn an_edit_write_checks_the_file_is_still_what_was_read_and_otherwise_writes_nothing() {
    let (_dir, root) = ws();
    let path = at(&root, "a.txt");
    std::fs::write(&path, "before\n").unwrap();
    let checked = |content: &str, expected: &str| {
        let op = write(path.clone(), content);
        run(&command(&op, Some(expected)).unwrap(), &root)
    };

    assert_eq!(checked("after\n", &sha("before\n")).0, 0);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "after\n");

    let (code, out) = checked("lost\n", &sha("before\n"));
    assert_eq!(code, CONFLICT_EXIT);
    assert!(out.contains("changed since it was read"), "{out}");
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "after\n",
        "not overwritten"
    );

    let gone = write(at(&root, "gone.txt"), "x");
    let (code, _) = run(&command(&gone, Some(&sha(""))).unwrap(), &root);
    assert_ne!(
        code, 0,
        "a file that disappeared after its read is not recreated"
    );
    assert!(!root.join("gone.txt").exists());
}

#[test]
fn a_write_beyond_the_limit_is_refused_before_anything_runs() {
    let big = "z".repeat(WRITE_LIMIT + 1);
    let refused = command(&write("/w/a".into(), &big), None).unwrap_err();
    assert!(refused.contains("没有写入"), "{refused}");
    assert!(command(&write("/w/a".into(), &big[1..]), None).is_ok());
}

#[test]
fn a_listing_marks_folders_shows_dotfiles_and_says_why_it_cannot_list() {
    let (_dir, root) = ws();
    std::fs::create_dir_all(root.join("d/sub")).unwrap();
    std::fs::write(root.join("d/.hidden"), "").unwrap();
    std::fs::write(root.join("d/f.txt"), "").unwrap();
    let list = |path: String| run(&command(&FileOp::List { path }, None).unwrap(), &root);

    assert_eq!(list(at(&root, "d")), (0, ".hidden\nf.txt\nsub/\n".into()));
    let (code, out) = list(at(&root, "none"));
    assert_eq!(code, 66);
    assert!(out.starts_with("Path not found: "), "{out}");
    let (code, out) = list(at(&root, "d/f.txt"));
    assert_eq!(code, 67);
    assert!(out.starts_with("Not a directory: "), "{out}");
}

fn grep(pattern: &str, path: String, limit: u32) -> FileOp {
    FileOp::Grep {
        pattern: pattern.into(),
        path,
        glob: None,
        ignore_case: false,
        literal: false,
        context: 0,
        limit,
    }
}

#[test]
fn grep_finds_lines_skips_git_and_node_modules_and_keeps_to_its_limit() {
    let (_dir, root) = ws();
    for (rel, text) in [
        ("src/a.ts", "let a = 1;\nlet b = 2;\n"),
        ("src/b.js", "let c = 3;\n"),
        (".git/x", "let git = 1;\n"),
        ("node_modules/m/i.js", "let dep = 1;\n"),
    ] {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), text).unwrap();
    }
    let found = |op: &FileOp| run(&command(op, None).unwrap(), &root);

    let (code, out) = found(&grep("let [ab]", at(&root, "src"), 100));
    assert_eq!(code, 0);
    let mut lines: Vec<&str> = out.lines().collect();
    lines.sort_unstable();
    let a = at(&root, "src/a.ts");
    assert_eq!(
        lines,
        [format!("{a}:1:let a = 1;"), format!("{a}:2:let b = 2;")]
    );
    let everywhere = found(&grep("let", root.display().to_string(), 100)).1;
    assert_eq!(
        everywhere.lines().count(),
        3,
        "not in .git or node_modules: {everywhere}"
    );
    assert_eq!(
        found(&grep("let", at(&root, "src"), 1)).1.lines().count(),
        1
    );
    assert_eq!(
        found(&grep("nowhere", at(&root, "src"), 100)),
        (1, String::new())
    );
    let only_js = FileOp::Grep {
        pattern: "LET C".into(),
        path: at(&root, "src"),
        glob: Some("**/*.js".into()),
        ignore_case: true,
        literal: true,
        context: 0,
        limit: 100,
    };
    let (code, out) = found(&only_js);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            format!("{}:1:let c = 3;\n", at(&root, "src/b.js")).as_str()
        )
    );
    let context = FileOp::Grep {
        pattern: "let b".into(),
        path: at(&root, "src/a.ts"),
        glob: None,
        ignore_case: false,
        literal: false,
        context: 1,
        limit: 100,
    };
    let file = at(&root, "src/a.ts");
    assert_eq!(
        found(&context).1,
        format!("{file}-1-let a = 1;\n{file}:2:let b = 2;\n")
    );
}

#[test]
fn find_matches_names_or_paths_relative_to_where_it_looks_and_keeps_to_its_limit() {
    let (_dir, root) = ws();
    for rel in [
        "a.js",
        "src/b.js",
        "src/x/c.spec.ts",
        "node_modules/d.js",
        ".git/e.js",
    ] {
        std::fs::create_dir_all(root.join(rel).parent().unwrap()).unwrap();
        std::fs::write(root.join(rel), "").unwrap();
    }
    let find = |pattern: &str, path: String, limit| {
        let op = FileOp::Find {
            pattern: pattern.into(),
            path,
            limit,
        };
        let (code, out) = run(&command(&op, None).unwrap(), &root);
        let mut lines: Vec<String> = out.lines().map(str::to_owned).collect();
        lines.sort();
        (code, lines)
    };
    let names = |found: &[&str]| found.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    assert_eq!(
        find("*.js", at(&root, "."), 100),
        (0, names(&["a.js", "src/b.js"]))
    );
    assert_eq!(
        find("src/**/*.spec.ts", at(&root, "."), 100),
        (0, names(&["src/x/c.spec.ts"]))
    );
    assert_eq!(find("*.js", at(&root, "src"), 100), (0, names(&["b.js"])));
    assert_eq!(find("*.js", at(&root, "."), 1).1.len(), 1);
    assert_eq!(find("*.js", at(&root, "none"), 100).0, 66);
}

#[test]
fn a_name_with_quotes_and_shell_syntax_is_one_argument() {
    let (_dir, root) = ws();
    let name = "it's $(touch pwned) `x`.txt";
    std::fs::write(root.join(name), "SAFE\n").unwrap();

    let (code, out) = run(&command(&read(at(&root, name)), None).unwrap(), &root);
    assert_eq!((code, out.as_str()), (0, "SAFE\n"));
    let found = run(
        &command(&grep("SAFE", at(&root, name), 10), None).unwrap(),
        &root,
    );
    assert_eq!(found.0, 0);
    assert!(!root.join("pwned").exists());
}

#[test]
fn only_what_lies_outside_the_workspace_is_declared_by_its_nearest_existing_location() {
    let (_ws_dir, root) = ws();
    let (_out_dir, outside) = ws();
    std::fs::write(outside.join("secret.txt"), "S").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();

    assert_eq!(declared(&read(at(&root, "a.txt")), &root), []);
    assert_eq!(declared(&write(at(&root, "new/dir/a.txt"), ""), &root), []);
    assert_eq!(
        declared(&read(at(&outside, "secret.txt")), &root),
        [RequestedAccess {
            path: at(&outside, "secret.txt"),
            action: AccessAction::Read
        }]
    );
    assert_eq!(
        declared(&write(at(&outside, "new/b.txt"), ""), &root),
        [RequestedAccess {
            path: outside.display().to_string(),
            action: AccessAction::Write
        }],
        "a new file outside is declared by the folder that exists"
    );
    assert_eq!(
        declared(&read(at(&root, "link/secret.txt")), &root),
        [RequestedAccess {
            path: at(&root, "link/secret.txt"),
            action: AccessAction::Read
        }],
        "a link inside the workspace that leads outside is declared"
    );
    assert_eq!(declared(&FileOp::Abandon { detail: "x".into() }, &root), []);
}

#[test]
fn a_write_target_is_its_real_location_and_its_path_in_the_workspace() {
    let (_dir, root) = ws();
    std::fs::create_dir(root.join("real")).unwrap();
    std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();

    assert_eq!(
        written(&write(at(&root, "alias/new.txt"), ""), &root),
        Some((at(&root, "real/new.txt"), Some("real/new.txt".into())))
    );
    assert_eq!(written(&read(at(&root, "a")), &root), None);
    assert_eq!(
        written(&write("/nowhere-durio/a".into(), ""), &root),
        Some(("/nowhere-durio/a".into(), None))
    );
}

/// 登记的目标是写入实际落到的位置；说明不了时不登记目标（写入范围按整个根目录），不拿另一个位置充数。
#[test]
fn a_step_target_is_recorded_only_where_it_is_the_real_location() {
    let (_dir, root) = ws();
    std::fs::create_dir(root.join("real")).unwrap();
    std::os::unix::fs::symlink(root.join("real"), root.join("alias")).unwrap();
    std::os::unix::fs::symlink(root.join("x"), root.join("dangling")).unwrap();
    std::fs::create_dir(root.join("k3y-in-path")).unwrap();
    let none = Redactor::default();

    assert_eq!(
        recorded_target(&root.join("alias/new.txt"), &none),
        Some(at(&root, "real/new.txt"))
    );
    assert_eq!(
        recorded_target(&root.join("dangling"), &none),
        None,
        "a write through a dangling link creates the file it points to, not the link"
    );
    assert_eq!(
        recorded_target(&root.join("dangling/deeper.txt"), &none),
        None
    );
    assert_eq!(
        recorded_target(
            &root.join("k3y-in-path/a.txt"),
            &Redactor::new(["k3y".to_owned()])
        ),
        None,
        "a redacted path is not where the write lands"
    );
}

#[test]
fn each_step_is_recorded_by_what_it_does_and_where() {
    let root = Path::new("/w");
    let find = FileOp::Find {
        pattern: "*.ts".into(),
        path: "/w".into(),
        limit: 10,
    };
    let cases = [
        (
            FileTool::Read,
            read("/w/a.txt".into()),
            "read a.txt",
            "read",
        ),
        (
            FileTool::Edit,
            write("/w/a.txt".into(), ""),
            "edit a.txt",
            "write",
        ),
        (
            FileTool::Ls,
            FileOp::List { path: "/w".into() },
            "ls .",
            "list",
        ),
        (
            FileTool::Grep,
            grep("TODO", "/w/src".into(), 10),
            "grep TODO in src",
            "grep",
        ),
        (FileTool::Find, find, "find *.ts in .", "find"),
        (
            FileTool::Read,
            read("/elsewhere/b".into()),
            "read /elsewhere/b",
            "read",
        ),
        (
            FileTool::Edit,
            FileOp::Abandon {
                detail: "no".into(),
            },
            "edit",
            "abandon",
        ),
    ];
    for (tool, op, described, name) in cases {
        assert_eq!(
            (describe(tool, &op, root).as_str(), StepOp::of(&op).name()),
            (described, name)
        );
    }
    assert_eq!(path_of(&FileOp::Abandon { detail: "x".into() }), None);
    let abandoned = command(
        &FileOp::Abandon {
            detail: "Could not find x".into(),
        },
        None,
    );
    assert_eq!(
        abandoned.unwrap_err(),
        "Provider 没有写入就结束了这次调用：Could not find x"
    );
}
