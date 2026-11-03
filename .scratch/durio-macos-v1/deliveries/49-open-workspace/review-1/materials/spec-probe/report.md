# Ticket 49 independent Spec review

Candidate: `edae5e186b1699a669bb1f708f6d778b87317b44`; baseline: `4baa82412797321b0add237dc810fd04f10f364b`; product code: `1d6897fae103cee075132102749bd54f12c26b38`. Worktree clean before/after. Only this candidate was reviewed; ticket 48 repair is excluded.

## P2 findings

1. **Replaced directory inherits old Workspace identity.** `apps/desktop/src-tauri/src/store.rs:298-305` selects solely by `root_path`; `workspace.rs:108-118` also calls a new ordinary directory at that path Available. Spec: issue 22 line 95: “原路径被其他目录占用时不自动复用旧身份、记忆与权限”. Trigger: open original, rename it away, create a different directory at the same path, reopen. `identity-probe.log` shows identical original/replacement ID, `reused=true`, and current Available. This is single-Workspace identity correctness, not a demand for relocation or multi-Workspace UI.

2. **Historical Workspace registration loses its production read path.** `store.rs:377` makes `workspaces()` test-only, and `main.rs:176-185` no longer registers `list_workspaces`. Spec issue 49 line 28: “基础历史登记仍能查询”. Trigger: upgrade a P0 store with an earlier registration that never had a Run and whose directory has moved. Migration 8 intentionally leaves current empty; `current_workspace` returns None, `list_runs` returns no registration, and the nonexistent path cannot be reopened. Existing rows and the test-only query do not provide production registration lookup. A read-only query suffices; no management UI expansion is required.

3. **A folder removed before persistence is committed as successfully opened/available.** `workspace.rs:200-207`. Spec issue 49 lines 26-28: “失败不切换到错误目录或保留误导性的成功状态”; “目录消失或不可用按既定规则拒绝／提示”. Deterministic `check-save-probe.log` uses real Workbench::open and check, stops polling the open future after the check completion wake, renames the directory, then resumes before any store write. Output: `path_exists=false`, Opened/Available, current persisted, immediately queried current Missing. This is pre-acceptance invalidation, not an arbitrary post-completion filesystem change, and does not demand an atomic FS+DB transaction or watcher.

## Probe evidence

Both probes are appended to a git-archive copy in `source/apps/desktop/src-tauri/src/workspace/tests.rs`; production source is unchanged (see product-hashes.json). The target cache is an independent APFS clone. Only synthetic temp projects/app data, no credentials, real models, application launch, TCC change, or other worktree writes.

Commands (from source/):
- `cargo test --offline -p durio-desktop review_replacing_a_folder_at_the_same_path_must_not_reuse_its_identity -- --exact workspace::tests::review_replacing_a_folder_at_the_same_path_must_not_reuse_its_identity --nocapture` → exit 101, one expected behavioral assertion failed; original output identity-probe.log.
- `cargo test --offline -p durio-desktop review_removal_after_check_before_store_must_not_report_opened_available -- --exact workspace::tests::review_removal_after_check_before_store_must_not_report_opened_available --nocapture` → exit 101, one expected behavioral assertion failed; original output check-save-probe.log.

These are independent review probes, not implementation-period RED history or check:evidence receipts. Original first outputs retained; no reruns to manufacture historical RED.

## Validation reused and remaining bounds

Final pnpm check receipt is PASS at product SHA 1d6897fa; all 101 input hashes match this candidate. source.diff SHA256 matches c6ebdae475177c97982f9252abe2ebe2efde3c8a6301ad0c876c3aba8102d8c1. Screenshots 49-03/09/11 inspected: actual visible current root, missing-directory refusal and macOS denial match the record. Native panel/TCC manual actions are reported user observations; debug/ad-hoc evidence is not Tier A stable-signature acceptance. No all-suite rerun.

No scope creep found. `/System/Volumes/Data/...` rejection is conservative and does not bypass TCC; no clear ticket-specific support promise establishes it as a defect. Old P0 forbidden-root Run revalidation remains a disclosed risk for later execution authorization work: the precise user scope only required host-side refusal of missing/unavailable directories, so no ticket 55 scope is imported as a blocker here.

Spec: 3 findings, worst P2. Standards not assessed by this reviewer.
