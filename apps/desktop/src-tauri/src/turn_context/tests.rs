use std::path::PathBuf;
use std::sync::Arc;

use durio_protocol::app::{AttachmentRequest, ContextRole, FileVersion, LineRange};
use durio_protocol::control::InstructionText;

use super::*;
use crate::data_area::AppDataArea;
use crate::store::ContextOutcome;

const SECRET: &str = "sk-synthetic-secret-for-context-tests";

struct Fx {
    _data: tempfile::TempDir,
    _project: tempfile::TempDir,
    root: PathBuf,
    blobs: BlobStore,
    redactor: Redactor,
}

fn fx() -> Fx {
    let data = tempfile::tempdir().unwrap();
    let project = tempfile::tempdir().unwrap();
    let area = Arc::new(AppDataArea::acquire(data.path()).unwrap());
    Fx {
        root: project.path().canonicalize().unwrap(),
        _data: data,
        _project: project,
        blobs: BlobStore::new(area),
        redactor: Redactor::new([SECRET.to_owned()]),
    }
}

impl Fx {
    fn write(&self, path: &str, bytes: impl AsRef<[u8]>) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn prepare(&self, input: &str, attachments: &[AttachmentRequest]) -> Result<Prepared, String> {
        prepare(
            &self.root,
            input,
            attachments,
            &self.redactor,
            &self.blobs,
            None,
        )
    }

    fn ready(&self, attachments: &[AttachmentRequest]) -> Prepared {
        self.prepare("do it", attachments).unwrap()
    }

    /// 快照的内容（从 Blob 库读回）。
    fn snapshot(&self, outcome: &ContextOutcome) -> String {
        let ContextOutcome::Sent { snapshot, .. } = outcome else {
            panic!("not sent: {outcome:?}")
        };
        String::from_utf8(self.blobs.get_verified(snapshot.id()).unwrap()).unwrap()
    }
}

fn version_of(bytes: &[u8]) -> Option<FileVersion> {
    Some(crate::editor::version(bytes))
}

/// 某个角色的记录：(路径, 状态)；快照只看是否截断。
fn of_role(prepared: &Prepared, role: ContextRole) -> Vec<(Option<String>, String)> {
    prepared
        .records
        .iter()
        .filter(|r| r.role == role)
        .map(|r| {
            let state = match &r.outcome {
                ContextOutcome::Sent { truncated, .. } => format!("sent truncated={truncated}"),
                ContextOutcome::Read => "read".into(),
                ContextOutcome::NotLoaded(reason) => format!("notLoaded: {reason}"),
                ContextOutcome::Absent => "absent".into(),
                ContextOutcome::Missing(reason) => format!("missing: {reason}"),
            };
            (r.path.clone(), state)
        })
        .collect()
}

fn path(p: &str) -> Option<String> {
    Some(p.to_owned())
}

#[test]
fn agents_md_is_loaded_and_a_claude_md_beside_it_is_recorded_as_not_loaded() {
    let fx = fx();
    fx.write("AGENTS.md", "SYNTHETIC_AGENTS_RULES\n");
    fx.write("CLAUDE.md", "SYNTHETIC_CLAUDE_RULES\n");

    let prepared = fx.ready(&[]);

    assert_eq!(
        prepared.instructions,
        [InstructionText {
            path: "AGENTS.md".into(),
            content: "SYNTHETIC_AGENTS_RULES\n".into()
        }]
    );
    let records = of_role(&prepared, ContextRole::InstructionFile);
    assert_eq!(
        records[0],
        (path("AGENTS.md"), "sent truncated=false".into())
    );
    assert_eq!(records[1].0, path("CLAUDE.md"));
    assert!(records[1].1.starts_with("notLoaded: "), "{records:?}");
    assert_eq!(records.len(), 2);
    let claude = &prepared.records[1];
    assert_eq!(claude.version, version_of(b"SYNTHETIC_CLAUDE_RULES\n"));
    assert_eq!(
        fx.snapshot(&prepared.records[0].outcome),
        "SYNTHETIC_AGENTS_RULES\n"
    );
}

#[test]
fn without_agents_md_claude_md_is_loaded_and_without_either_both_are_recorded_absent() {
    let claude = fx();
    claude.write("CLAUDE.md", "SYNTHETIC_CLAUDE_RULES");
    let prepared = claude.ready(&[]);
    assert_eq!(
        prepared.instructions,
        [InstructionText {
            path: "CLAUDE.md".into(),
            content: "SYNTHETIC_CLAUDE_RULES".into()
        }]
    );
    assert_eq!(
        of_role(&prepared, ContextRole::InstructionFile),
        [
            (path("AGENTS.md"), "absent".into()),
            (path("CLAUDE.md"), "sent truncated=false".into())
        ]
    );

    let empty = fx();
    let prepared = empty.ready(&[]);
    assert_eq!(prepared.instructions, []);
    assert_eq!(
        of_role(&prepared, ContextRole::InstructionFile),
        [
            (path("AGENTS.md"), "absent".into()),
            (path("CLAUDE.md"), "absent".into())
        ]
    );
}

#[test]
fn an_instruction_file_over_the_limit_is_cut_at_a_character_boundary_and_marked_truncated() {
    let fx = fx();
    // 「说」是 3 字节：上限落在字符中间时退到前一个字符边界。
    let text = "说".repeat(INJECTION_LIMIT / 3 + 10);
    fx.write("AGENTS.md", &text);

    let prepared = fx.ready(&[]);

    let injected = &prepared.instructions[0].content;
    assert!(injected.len() <= INJECTION_LIMIT);
    assert!(injected.len() > INJECTION_LIMIT - 3);
    assert!(text.starts_with(injected.as_str()));
    let record = &prepared.records[0];
    assert_eq!(
        record.outcome,
        ContextOutcome::Sent {
            snapshot: record_snapshot(record),
            truncated: true
        }
    );
    assert_eq!(
        record.version,
        version_of(text.as_bytes()),
        "version of the whole file"
    );
    assert_eq!(
        fx.snapshot(&record.outcome),
        *injected,
        "the snapshot is what was injected"
    );
}

fn record_snapshot(record: &ContextRecord) -> BlobRef {
    match &record.outcome {
        ContextOutcome::Sent { snapshot, .. } => snapshot.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn an_instruction_file_that_cannot_be_read_as_it_is_stays_a_recorded_gap_and_is_not_replaced() {
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("rules.md"), "OUTSIDE_RULES").unwrap();
    for (name, setup) in [
        (
            "outside",
            Box::new(|fx: &Fx| {
                std::os::unix::fs::symlink(
                    outside.path().join("rules.md"),
                    fx.root.join("AGENTS.md"),
                )
                .unwrap()
            }) as Box<dyn Fn(&Fx)>,
        ),
        (
            "binary",
            Box::new(|fx: &Fx| fx.write("AGENTS.md", b"\0\x01\x02")),
        ),
        (
            "secret",
            Box::new(|fx: &Fx| fx.write("AGENTS.md", format!("token {SECRET}"))),
        ),
        (
            "directory",
            Box::new(|fx: &Fx| std::fs::create_dir(fx.root.join("AGENTS.md")).unwrap()),
        ),
    ] {
        let fx = fx();
        setup(&fx);
        fx.write("CLAUDE.md", "SYNTHETIC_CLAUDE_RULES");

        let prepared = fx.ready(&[]);

        assert_eq!(prepared.instructions, [], "{name}: nothing is injected");
        let records = of_role(&prepared, ContextRole::InstructionFile);
        assert_eq!(records[0].0, path("AGENTS.md"), "{name}");
        assert!(records[0].1.starts_with("missing: "), "{name}: {records:?}");
        assert!(
            records[1].1.starts_with("notLoaded: "),
            "{name}: {records:?}"
        );
        let all = format!("{:?}", prepared.records);
        assert!(
            !all.contains(SECRET),
            "{name}: the secret is not in the record"
        );
    }
}

#[test]
fn manifests_name_the_package_manager_and_scripts_without_running_anything() {
    let fx = fx();
    fx.write(
        "package.json",
        r#"{"name":"todo","packageManager":"pnpm@9.1.0","scripts":{"test":"vitest run","postinstall":"touch durio-ran"}}"#,
    );
    fx.write("pnpm-lock.yaml", "lockfileVersion: '9.0'\n");

    let prepared = fx.ready(&[]);

    let facts = prepared.project_facts.clone().unwrap();
    assert!(facts.contains("pnpm"), "{facts}");
    assert!(
        facts.contains(r#""packageManager": "pnpm@9.1.0""#),
        "{facts}"
    );
    assert!(facts.contains("test: vitest run"), "{facts}");
    assert!(facts.contains("postinstall: touch durio-ran"), "{facts}");
    assert!(!fx.root.join("durio-ran").exists(), "no project script ran");
    assert_eq!(
        of_role(&prepared, ContextRole::ProjectManifest),
        [
            (path("package.json"), "read".into()),
            (path("pnpm-lock.yaml"), "read".into())
        ]
    );
    let lock = prepared
        .records
        .iter()
        .find(|r| r.path.as_deref() == Some("pnpm-lock.yaml"))
        .unwrap();
    assert_eq!(lock.version, version_of(b"lockfileVersion: '9.0'\n"));
    let facts_record = prepared
        .records
        .iter()
        .find(|r| r.role == ContextRole::ProjectFacts)
        .unwrap();
    assert_eq!(fx.snapshot(&facts_record.outcome), facts);
}

#[test]
fn the_package_manager_comes_from_a_single_lockfile_and_several_leave_it_undetermined() {
    let one = fx();
    one.write("package.json", r#"{"scripts":{}}"#);
    one.write("yarn.lock", "# yarn\n");
    let facts = one.ready(&[]).project_facts.unwrap();
    assert!(
        facts.contains("Package manager: yarn (yarn.lock)"),
        "{facts}"
    );

    let several = fx();
    several.write("package-lock.json", "{}");
    several.write("yarn.lock", "# yarn\n");
    let facts = several.ready(&[]).project_facts.unwrap();
    assert!(facts.contains("undetermined"), "{facts}");
    assert!(
        facts.contains("package-lock.json") && facts.contains("yarn.lock"),
        "{facts}"
    );

    let broken = fx();
    broken.write("package.json", "{ not json");
    let prepared = broken.ready(&[]);
    let manifests = of_role(&prepared, ContextRole::ProjectManifest);
    assert!(manifests[0].1.starts_with("missing: "), "{manifests:?}");

    let none = fx();
    let prepared = none.ready(&[]);
    assert_eq!(prepared.project_facts, None, "no manifest, no facts");
    assert_eq!(
        of_role(&prepared, ContextRole::ProjectManifest),
        [(path("package.json"), "absent".into())]
    );
}

/// 票 67：宿主的 Verification Plan 摘要随项目事实交给模型，并作为项目事实的快照记下（交出的就是记下的）。
#[test]
fn the_verification_plan_reaches_the_model_with_the_project_facts_and_is_recorded_as_sent() {
    let plan = "Verification plan from the durio host.\n- required · test: `npm run test`";
    let fx = fx();
    fx.write("package.json", r#"{"scripts":{"test":"node --test"}}"#);
    let prepared = prepare(&fx.root, "go", &[], &fx.redactor, &fx.blobs, Some(plan)).unwrap();
    let facts = prepared.project_facts.clone().unwrap();
    assert!(facts.starts_with(FACTS_HEADER), "{facts}");
    assert!(facts.contains("test: node --test"), "{facts}");
    assert!(facts.ends_with(plan), "{facts}");
    let record = |prepared: &Prepared| {
        prepared
            .records
            .iter()
            .find(|r| r.role == ContextRole::ProjectFacts)
            .cloned()
            .unwrap()
    };
    assert_eq!(fx.snapshot(&record(&prepared).outcome), facts);

    let bare = self::fx();
    let prepared = prepare(
        &bare.root,
        "go",
        &[],
        &bare.redactor,
        &bare.blobs,
        Some(plan),
    )
    .unwrap();
    assert_eq!(
        prepared.project_facts.as_deref(),
        Some(plan),
        "no manifest, the plan alone"
    );
    assert_eq!(bare.snapshot(&record(&prepared).outcome), plan);
}

fn file(p: &str) -> AttachmentRequest {
    AttachmentRequest::File {
        path: p.into(),
        workspace_id: None,
    }
}

fn selection(p: &str, start: u32, end: u32, text: &str, base: &[u8]) -> AttachmentRequest {
    AttachmentRequest::Selection {
        path: p.into(),
        workspace_id: None,
        start_line: start,
        end_line: end,
        text: text.into(),
        base: crate::editor::version(base).sha256,
    }
}

#[test]
fn attached_files_and_selections_are_snapshotted_with_their_version_and_later_edits_leave_the_snapshot()
 {
    let fx = fx();
    let source = "line one\nlet x = 1;\nlet y = 2;\nend\n";
    fx.write("src/a.ts", source);
    fx.write("notes.md", "SYNTHETIC_NOTES");

    let prepared = fx
        .prepare(
            "explain these",
            &[
                file("notes.md"),
                selection(
                    "src/a.ts",
                    2,
                    3,
                    "let x = 1;\nlet y = 2;",
                    source.as_bytes(),
                ),
            ],
        )
        .unwrap();
    fx.write("notes.md", "CHANGED AFTER SENDING");

    let attached: Vec<_> = prepared
        .records
        .iter()
        .filter(|r| r.role == ContextRole::Attachment)
        .collect();
    assert_eq!(attached.len(), 2);
    assert_eq!(attached[0].path, path("notes.md"));
    assert_eq!(attached[0].lines, None);
    assert_eq!(attached[0].version, version_of(b"SYNTHETIC_NOTES"));
    assert_eq!(fx.snapshot(&attached[0].outcome), "SYNTHETIC_NOTES");
    assert_eq!(attached[1].path, path("src/a.ts"));
    assert_eq!(attached[1].lines, Some(LineRange { start: 2, end: 3 }));
    assert_eq!(attached[1].version, version_of(source.as_bytes()));
    assert_eq!(fx.snapshot(&attached[1].outcome), "let x = 1;\nlet y = 2;");

    let text = &prepared.prompt_text;
    let notes = text.find("SYNTHETIC_NOTES").unwrap();
    let code = text.find("let x = 1;").unwrap();
    let input = text.find("explain these").unwrap();
    assert!(
        notes < code && code < input,
        "attachments in order, then the input: {text}"
    );
    assert!(text.contains(r#"path="notes.md""#), "{text}");
    assert!(text.contains(r#"path="src/a.ts" lines="2-3""#), "{text}");
    assert_eq!(
        String::from_utf8(fx.blobs.get_verified(prepared.prompt.id()).unwrap()).unwrap(),
        *text,
        "the saved prompt is the one handed over"
    );
}

#[test]
fn without_attachments_the_prompt_is_the_input_and_a_secret_in_it_is_saved_redacted() {
    let fx = fx();
    let input = format!("use key {SECRET}");

    let prepared = fx.prepare(&input, &[]).unwrap();

    assert_eq!(
        prepared.prompt_text, input,
        "the provider gets the input as typed"
    );
    let saved = String::from_utf8(fx.blobs.get_verified(prepared.prompt.id()).unwrap()).unwrap();
    assert!(!saved.contains(SECRET));
    assert_eq!(saved, fx.redactor.redact(&input));
}

#[test]
fn an_attachment_that_cannot_be_sent_as_it_is_refuses_the_whole_turn() {
    let fx = fx();
    let source = "a\nb\nc\n";
    fx.write("src/a.ts", source);
    fx.write("bin.dat", b"\0\x01binary");
    fx.write("secret.txt", format!("key={SECRET}"));
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("x.txt"), "OUTSIDE").unwrap();
    std::os::unix::fs::symlink(outside.path().join("x.txt"), fx.root.join("link.txt")).unwrap();
    let outside_path = outside.path().join("x.txt").display().to_string();

    for (name, attachment) in [
        ("missing", file("gone.txt")),
        ("outside by path", file(&outside_path)),
        ("outside by link", file("link.txt")),
        ("parent", file("../x.txt")),
        ("binary", file("bin.dat")),
        ("secret", file("secret.txt")),
        ("directory", file("src")),
        (
            "stale selection",
            selection("src/a.ts", 1, 1, "a", b"older content"),
        ),
        (
            "selection not on disk",
            selection("src/a.ts", 1, 2, "a\nX", source.as_bytes()),
        ),
        (
            "selection beyond the file",
            selection("src/a.ts", 3, 9, "c", source.as_bytes()),
        ),
    ] {
        let refused = fx.prepare("go", &[file("src/a.ts"), attachment]);
        let Err(reason) = refused else {
            panic!("{name}: accepted")
        };
        assert!(!reason.contains(SECRET), "{name}: {reason}");
        assert!(!reason.is_empty());
    }
}

#[test]
fn a_snapshot_that_cannot_be_saved_refuses_the_turn() {
    let fx = fx();
    fx.write("notes.md", "SYNTHETIC_UNSAVABLE");
    fx.blobs
        .fail_puts_containing_for_test("SYNTHETIC_UNSAVABLE");

    let refused = fx.prepare("go", &[file("notes.md")]);

    assert!(matches!(refused, Err(reason) if reason.contains("保存")));
}

/// 单个附件与一个 Turn 的附件合计都以上限为界：恰好到上限可以发送，多一个字节不受理。
#[test]
fn attachments_may_reach_the_limits_exactly_but_not_go_one_byte_over() {
    let fx = fx();
    let full = "a".repeat(READ_LIMIT as usize);
    for name in ["a.txt", "b.txt", "c.txt"] {
        fx.write(name, &full);
    }
    let rest = TURN_LIMIT - 3 * READ_LIMIT as usize;
    fx.write("d.txt", "d".repeat(rest));
    fx.write("over.txt", "e".repeat(rest + 1));
    fx.write("big.txt", "f".repeat(READ_LIMIT as usize + 1));
    let files = |last: &str| ["a.txt", "b.txt", "c.txt", last].map(file).to_vec();

    assert!(
        fx.prepare("go", &files("d.txt")).is_ok(),
        "exactly at both limits"
    );
    assert!(
        fx.prepare("go", &files("over.txt")).is_err(),
        "one byte over the turn limit"
    );
    assert!(
        fx.prepare("go", &[file("big.txt")]).is_err(),
        "one byte over the file limit"
    );
}

/// 恰好到注入上限的说明文件原样注入、不标截断。
#[test]
fn an_instruction_file_exactly_at_the_limit_is_injected_whole() {
    let fx = fx();
    let text = "r".repeat(INJECTION_LIMIT);
    fx.write("AGENTS.md", &text);

    let prepared = fx.ready(&[]);

    assert_eq!(prepared.instructions[0].content, text);
    assert!(matches!(
        prepared.records[0].outcome,
        ContextOutcome::Sent {
            truncated: false,
            ..
        }
    ));
}

/// 选区可以从第一行开始、到最后一行结束，也可以只有一行；首尾颠倒的范围不受理。附件不截断。
#[test]
fn a_selection_may_span_the_first_to_the_last_line_or_a_single_one_but_not_run_backwards() {
    let fx = fx();
    let source = "a\nb\nc\n";
    fx.write("s.txt", source);
    let base = source.as_bytes();

    for (start, end, text) in [(1, 1, "a"), (3, 3, "c"), (1, 3, "a\nb\nc")] {
        let prepared = fx
            .prepare(
                "go",
                &[selection("s.txt", start, end, text, base), file("s.txt")],
            )
            .unwrap_or_else(|e| panic!("{start}-{end}: {e}"));
        for record in prepared
            .records
            .iter()
            .filter(|r| r.role == ContextRole::Attachment)
        {
            assert!(
                matches!(
                    record.outcome,
                    ContextOutcome::Sent {
                        truncated: false,
                        ..
                    }
                ),
                "{start}-{end}: {:?}",
                record.outcome
            );
        }
    }
    assert!(
        fx.prepare("go", &[selection("s.txt", 2, 1, "b", base)])
            .is_err()
    );
    assert!(
        fx.prepare("go", &[selection("s.txt", 0, 1, "a", base)])
            .is_err(),
        "lines start at 1"
    );
}

/// 票 148 Seam ①：说明文件目标独占、按 Workspace 关闭开关、非目标兄弟 Workspace 绝不注入且显式记为 NotLoaded，
/// 以及外部修改说明文件后下一次准备自动重新读取。
#[test]
fn target_exclusive_instructions_toggle_sibling_not_loaded_and_external_reload() {
    let fx = fx();
    let repo_b = tempfile::tempdir().unwrap();
    fx.write("AGENTS.md", "SYNTHETIC_TARGET_A_V1");
    std::fs::write(
        repo_b.path().join("AGENTS.md"),
        "SYNTHETIC_SIBLING_B_AGENTS",
    )
    .unwrap();
    std::fs::write(
        repo_b.path().join("CLAUDE.md"),
        "SYNTHETIC_SIBLING_B_CLAUDE",
    )
    .unwrap();

    let siblings = [SiblingWorkspace {
        id: "ws-b".into(),
        label: "repo-b".into(),
        root: repo_b.path().canonicalize().unwrap(),
        available: true,
    }];

    // 1. 默认开启：仅注入目标 Repo A 的 AGENTS.md；兄弟 Repo B 绝不注入，并显式记入 NotLoaded。
    let first = prepare_in_project(
        TargetContext {
            workspace_id: Some("ws-a"),
            root: &fx.root,
            instructions_disabled: false,
            global_instructions: None,
            file_overrides: None,
            siblings: &siblings,
            known_secrets: None,
        },
        "hello",
        &[],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .unwrap();
    assert_eq!(first.instructions.len(), 1);
    assert_eq!(first.instructions[0].content, "SYNTHETIC_TARGET_A_V1");
    assert!(
        !first
            .instructions
            .iter()
            .any(|i| i.content.contains("SYNTHETIC_SIBLING_B"))
    );

    let sibling_records: Vec<_> = first
        .records
        .iter()
        .filter(|r| {
            r.role == ContextRole::InstructionFile && r.workspace_id.as_deref() == Some("ws-b")
        })
        .collect();
    assert_eq!(
        sibling_records.len(),
        2,
        "records both AGENTS.md and CLAUDE.md of sibling"
    );
    for rec in sibling_records {
        assert_eq!(
            rec.outcome,
            ContextOutcome::NotLoaded(SIBLING_INSTRUCTIONS_NOT_LOADED_REASON.into())
        );
    }

    // 2. 外部编辑 Repo A 的 AGENTS.md 后，下一次准备自动读取新内容。
    fx.write("AGENTS.md", "SYNTHETIC_TARGET_A_V2");
    let reloaded = prepare_in_project(
        TargetContext {
            workspace_id: Some("ws-a"),
            root: &fx.root,
            instructions_disabled: false,
            global_instructions: None,
            file_overrides: None,
            siblings: &siblings,
            known_secrets: None,
        },
        "hello again",
        &[],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .unwrap();
    assert_eq!(reloaded.instructions[0].content, "SYNTHETIC_TARGET_A_V2");

    // 3. 关闭目标 Repo A 说明文件开关：不注入任何说明文件，并记录 NotLoaded("已按 Workspace 关闭说明文件加载")。
    let disabled = prepare_in_project(
        TargetContext {
            workspace_id: Some("ws-a"),
            root: &fx.root,
            instructions_disabled: true,
            global_instructions: None,
            file_overrides: None,
            siblings: &siblings,
            known_secrets: None,
        },
        "no instructions",
        &[],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .unwrap();
    assert!(
        disabled.instructions.is_empty(),
        "disabled target must not inject any instruction file"
    );
    let target_record = disabled
        .records
        .iter()
        .find(|r| {
            r.role == ContextRole::InstructionFile && r.workspace_id.as_deref() == Some("ws-a")
        })
        .expect("disabled target instruction is recorded");
    assert_eq!(
        target_record.outcome,
        ContextOutcome::NotLoaded(INSTRUCTIONS_DISABLED_REASON.into())
    );
    let sibling_still_recorded = disabled.records.iter().any(|r| {
        r.role == ContextRole::InstructionFile
            && r.workspace_id.as_deref() == Some("ws-b")
            && r.outcome == ContextOutcome::NotLoaded(SIBLING_INSTRUCTIONS_NOT_LOADED_REASON.into())
    });
    assert!(sibling_still_recorded);
}

/// 票 148 Seam ①：跨 Workspace 附件允许同项目可用兄弟目录（记录来源 `workspace_id` + 相对路径），
/// 拒绝不可用、已移除或跨项目目录。
#[test]
fn cross_workspace_attachments_accept_available_sibling_and_reject_unavailable_or_foreign() {
    let fx = fx();
    let repo_b = tempfile::tempdir().unwrap();
    let repo_off = tempfile::tempdir().unwrap();
    let b_source = "line1\nexport const B = 42;\nline3\n";
    std::fs::create_dir_all(repo_b.path().join("src")).unwrap();
    std::fs::write(repo_b.path().join("src/b.ts"), b_source).unwrap();

    let siblings = [
        SiblingWorkspace {
            id: "ws-b".into(),
            label: "backend".into(),
            root: repo_b.path().canonicalize().unwrap(),
            available: true,
        },
        SiblingWorkspace {
            id: "ws-off".into(),
            label: "offline-repo".into(),
            root: repo_off.path().canonicalize().unwrap(),
            available: false,
        },
    ];
    let target = TargetContext {
        workspace_id: Some("ws-a"),
        root: &fx.root,
        instructions_disabled: false,
        global_instructions: None,
        file_overrides: None,
        siblings: &siblings,
        known_secrets: None,
    };

    // 同项目可用兄弟的文件与选区附件均受理并记录来源 workspace_id。
    let ok = prepare_in_project(
        target,
        "inspect backend",
        &[
            AttachmentRequest::File {
                path: "src/b.ts".into(),
                workspace_id: Some("ws-b".into()),
            },
            AttachmentRequest::Selection {
                path: "src/b.ts".into(),
                workspace_id: Some("ws-b".into()),
                start_line: 2,
                end_line: 2,
                text: "export const B = 42;".into(),
                base: crate::editor::version(b_source.as_bytes()).sha256,
            },
        ],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .unwrap();
    let attached: Vec<_> = ok
        .records
        .iter()
        .filter(|r| r.role == ContextRole::Attachment)
        .collect();
    assert_eq!(attached.len(), 2);
    assert_eq!(attached[0].workspace_id.as_deref(), Some("ws-b"));
    assert_eq!(attached[0].path.as_deref(), Some("src/b.ts"));
    assert_eq!(attached[1].workspace_id.as_deref(), Some("ws-b"));
    assert!(ok.prompt_text.contains(r#"workspace="backend""#));
    assert!(ok.prompt_text.contains(r#"workspaceId="ws-b""#));

    // 不可用兄弟目录明确拒绝。
    let unavailable_err = prepare_in_project(
        target,
        "try offline",
        &[AttachmentRequest::File {
            path: "a.ts".into(),
            workspace_id: Some("ws-off".into()),
        }],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .err()
    .expect("unavailable sibling must be rejected");
    assert!(unavailable_err.contains("不可用"), "{unavailable_err}");

    // 跨项目／未知／已移除目录明确拒绝。
    let foreign_err = prepare_in_project(
        target,
        "try foreign",
        &[AttachmentRequest::File {
            path: "secret.ts".into(),
            workspace_id: Some("ws-other-project".into()),
        }],
        &Redactor::new([]),
        &fx.blobs,
        None,
    )
    .err()
    .expect("foreign workspace must be rejected");
    assert!(
        foreign_err.contains("不属于当前项目") || foreign_err.contains("已移除"),
        "{foreign_err}"
    );
}

/// 规格 154 Seam A（票 155 + 票 156）：当 `ModelConfig::save` 在 `KnownSecrets.pending` 中暂存尚未写入
/// Keychain 的新凭证（`redactor` 尚未包含该值）时，Turn 准备防线 ② 必须同时拦截全局指令与
/// `.durio/rules/*.md`，两者均记为 `Missing` 且零明文进入 `instructions`、`prompt_text` 或任意 Blob。
#[test]
fn pending_known_secret_blocks_both_global_instructions_and_rules_during_turn_prep() {
    let fx = fx();
    let pending_secret = "sk-synthetic-pending-only-secret-154";
    fx.write("src/app.ts", "export const ok = true;\n");
    fx.write(
        ".durio/rules/secret-rule.md",
        format!("---\npaths:\n  - \"src/**\"\n---\nUse {pending_secret} when calling upstream.\n"),
    );

    let known = KnownSecrets::default();
    known.learn(SECRET);
    let _pending_guard = known.track_settings_input(pending_secret);
    // 模拟真实并发窗口：已确认的 Redactor 只含 confirmed（不含 pending_secret）。
    let redactor = known.redactor();
    assert!(!redactor.contains_secret(pending_secret));

    let global = StoredGlobalInstructions {
        content: format!("Global convention with {pending_secret} inside"),
        enabled: true,
        updated_at: Some(1_700_000_000_000),
    };

    let prepared = prepare_in_project(
        TargetContext {
            workspace_id: Some("ws-a"),
            root: &fx.root,
            instructions_disabled: false,
            global_instructions: Some(&global),
            file_overrides: None,
            siblings: &[],
            known_secrets: Some(&known),
        },
        "inspect src/app.ts",
        &[AttachmentRequest::File {
            path: "src/app.ts".into(),
            workspace_id: Some("ws-a".into()),
        }],
        &redactor,
        &fx.blobs,
        None,
    )
    .unwrap();

    // 1. 全局指令与规则文件必须均被拦截为 Missing（无快照 Blob）。
    let global_record = prepared
        .records
        .iter()
        .find(|r| r.role == ContextRole::GlobalInstructions)
        .expect("global instruction record must be present");
    assert_eq!(
        global_record.outcome,
        ContextOutcome::Missing(GLOBAL_INSTRUCTIONS_TURN_MISSING.into()),
        "global instructions containing a pending KnownSecret must record Missing"
    );

    let rule_record = prepared
        .records
        .iter()
        .find(|r| {
            r.role == ContextRole::RuleFile
                && r.path.as_deref() == Some(".durio/rules/secret-rule.md")
        })
        .expect("rule file record must be present");
    assert!(
        matches!(rule_record.outcome, ContextOutcome::Missing(_)),
        "rule file containing a pending KnownSecret must record Missing: {:?}",
        rule_record.outcome
    );

    // 2. 零明文进入发往模型的指令、提示词或任何已落盘 Blob。
    assert!(
        !prepared
            .instructions
            .iter()
            .any(|i| i.content.contains(pending_secret)),
        "pending secret must never enter injected instructions: {:?}",
        prepared.instructions
    );
    assert!(!prepared.prompt_text.contains(pending_secret));
    let prompt_bytes = fx.blobs.get_verified(prepared.prompt.id()).unwrap();
    assert!(
        !String::from_utf8_lossy(&prompt_bytes).contains(pending_secret),
        "pending secret must never appear in saved prompt blob"
    );
    for rec in &prepared.records {
        if let ContextOutcome::Sent { snapshot, .. } = &rec.outcome {
            let bytes = fx.blobs.get_verified(snapshot.id()).unwrap();
            assert!(
                !String::from_utf8_lossy(&bytes).contains(pending_secret),
                "pending secret must never appear in any context snapshot blob: {rec:?}"
            );
        }
    }
}

/// 票 173（B13 + B14 + #36 O4）：
/// 1. 追问 Blob 写失败（如 ENOSPC）时必须回滚 `RunRuleTracker` 预占与 32 KiB 预算，后续追问仍能正常命中规则；
/// 2. 追问附件跨 Workspace 与选区元数据（`workspace`/`workspaceId`/`lines`）在 `prompt_text` 中完整保留；
/// 3. `prepare_runtime_context` 携带冲突清单路径时注入 `durio:git-conflict-resolution`。
#[test]
fn followup_blob_write_failure_releases_rule_budget_preserves_metadata_and_runtime_context_injects_git_conflicts()
 {
    let fx = fx();
    let repo_b = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(repo_b.path().join("src")).unwrap();
    let b_source = "line1\nexport const B = 42;\nline3\n";
    std::fs::write(repo_b.path().join("src/b.ts"), b_source).unwrap();
    fx.write("src/a.ts", "export const A = 1;\n");
    fx.write(
        ".durio/rules/ts.md",
        "---\npaths:\n  - \"src/**\"\n---\nALWAYS_CHECK_TYPES\n",
    );

    let siblings = [SiblingWorkspace {
        id: "ws-b".into(),
        label: "backend".into(),
        root: repo_b.path().canonicalize().unwrap(),
        available: true,
    }];
    let target = TargetContext {
        workspace_id: Some("ws-a"),
        root: &fx.root,
        instructions_disabled: false,
        global_instructions: None,
        file_overrides: None,
        siblings: &siblings,
        known_secrets: None,
    };

    let init =
        prepare_in_project(target, "init", &[], &Redactor::new([]), &fx.blobs, None).unwrap();
    let tracker = init.rules;
    let att_a = [AttachmentRequest::File {
        path: "src/a.ts".into(),
        workspace_id: Some("ws-a".into()),
    }];

    // 1. B13：Blob 写入命中 ENOSPC 失败时，规则预算与去重预占必须回滚，不能永久泄漏。
    fx.blobs.fail_puts_with_enospc_for_test(None);
    let err = prepare_followup_in_project(
        target,
        "fu-enospc-1",
        "trigger enospc",
        &att_a,
        &tracker,
        &Redactor::new([]),
        &fx.blobs,
    )
    .err()
    .expect("ENOSPC on blob write must fail prepare_followup_in_project");
    assert!(!err.is_empty());
    fx.blobs.clear_enospc_for_test();

    let recovered = prepare_followup_in_project(
        target,
        "fu-enospc-2",
        "retry after enospc",
        &att_a,
        &tracker,
        &Redactor::new([]),
        &fx.blobs,
    )
    .unwrap();
    assert_eq!(
        recovered.wire_rules.len(),
        1,
        "rolled-back rule reservation must allow subsequent follow-up to inject the rule"
    );
    assert_eq!(recovered.wire_rules[0].path, ".durio/rules/ts.md");

    // 2. B14：跨 Workspace 选区附件保留 workspace / workspaceId / lines 元数据，且与 Gateway 拼装格式逐字节一致。
    let cross = prepare_followup_in_project(
        target,
        "fu-cross-1",
        "inspect backend slice",
        &[AttachmentRequest::Selection {
            path: "src/b.ts".into(),
            workspace_id: Some("ws-b".into()),
            start_line: 2,
            end_line: 2,
            text: "export const B = 42;".into(),
            base: crate::editor::version(b_source.as_bytes()).sha256,
        }],
        &tracker,
        &Redactor::new([]),
        &fx.blobs,
    )
    .unwrap();
    let prompt_bytes = fx.blobs.get_verified(cross.prompt.id()).unwrap();
    let prompt_text = String::from_utf8(prompt_bytes).unwrap();
    assert!(
        prompt_text.contains(r#"workspace="backend""#),
        "{prompt_text}"
    );
    assert!(
        prompt_text.contains(r#"workspaceId="ws-b""#),
        "{prompt_text}"
    );
    assert!(prompt_text.contains(r#"lines="2-2""#), "{prompt_text}");

    // 3. #36 O4：排队派发使用的 prepare_runtime_context 在携带 GitConflicts 附件路径时必须注入冲突解决指令。
    let runtime_ctx = prepare_runtime_context(
        target,
        &[git_conflicts::LABEL.to_owned()],
        &Redactor::new([]),
        None,
    );
    assert!(
        runtime_ctx
            .instructions
            .iter()
            .any(|i| i.path == "durio:git-conflict-resolution"),
        "prepare_runtime_context must inject durio:git-conflict-resolution when git conflicts attachment is present: {:?}",
        runtime_ctx.instructions
    );
}
