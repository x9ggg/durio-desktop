# 改名前后：把四个测试名替换为占位符后，两份文件逐字节相同 → 只有名字变。
import sys
pairs = [
    ("provenance.rs", "apps/desktop/src-tauri/src/restore/tests/provenance.rs", [
        ("a_whole_batch_restore_lists_the_changes_it_kept_outside_the_agent_writes", "a_whole_batch_restore_lists_the_changes_it_kept_outside_agent_reach"),
        ("a_rename_is_not_inferred_across_the_agent_writes", "a_rename_is_not_inferred_across_the_edge_of_agent_write_reach")]),
    ("restoreView.test.ts", "apps/desktop/src/restoreView.test.ts", [
        ("changes outside the Agent writes cannot be rejected and a mixed source is a conflict", "changes Outside Agent Reach cannot be rejected and a mixed source is a conflict"),
        ("a restore lists the changes it kept outside the Agent writes without counting them as restored", "a restore lists the changes it kept Outside Agent Reach without counting them as restored")]),
]
d = sys.argv[1]
ok = True
for name, after_path, renames in pairs:
    before = open(f"{d}/{name}.before", encoding="utf-8").read()
    after = open(after_path, encoding="utf-8").read()
    for i, (old, new) in enumerate(renames):
        assert before.count(old) == 1 and after.count(new) == 1, (name, old)
        before = before.replace(old, f"<NAME{i}>")
        after = after.replace(new, f"<NAME{i}>")
    same = before == after
    ok &= same
    print(f"{name}: {'IDENTICAL' if same else 'DIFFERENT'} apart from {len(renames)} test names")
sys.exit(0 if ok else 1)
