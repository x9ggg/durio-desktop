"""代码 hook 成功后登记本票准备交付；不改其它票、总览或关闭状态。"""
import hashlib
import json
from pathlib import Path
import re
import subprocess

W = Path.cwd().resolve()
O = W / '.scratch/durio-macos-v1/deliveries/63-checkpoint-restore/sweep-2026-11-06'
head = subprocess.run(['git', 'rev-parse', 'HEAD'], capture_output=True, text=True, check=True).stdout.strip()
subject = subprocess.run(['git', 'log', '-1', '--format=%s'], capture_output=True, text=True, check=True).stdout.strip()
assert subject.startswith('test(63):'), subject
invocation = json.loads((O / 'checks/precommit-invocation.json').read_text())
commit_tree = subprocess.run(['git', 'rev-parse', 'HEAD^{tree}'], capture_output=True, text=True, check=True).stdout.strip()
assert commit_tree == invocation['stagedTree']
events = [json.loads(line) for line in (O / 'checks/precommit-supervision.jsonl').read_text().splitlines()]
assert events[-1]['event'] == 'end' and events[-1]['rc'] == 0 and not events[-1]['timed_out']
assert not any(event['event'] == 'BLOCKED' for event in events)
raw = (O / 'checks/precommit-product.txt').read_text(errors='replace')
assert '"checks":"pnpm check","exitCode":0' in raw
for item in json.loads((O / 'checks/final-unmutated-source-3.json').read_text())['files']:
    assert hashlib.sha256((W / item['file']).read_bytes()).hexdigest() == item['sha256']
summary = {'commit': head, 'subject': subject, 'stagedTree': commit_tree, 'stagedTreeMatchesCommit': True,
           'checks': 'pnpm check PASS on unchanged final product input', 'RUST_TEST_THREADS': '4', 'CARGO_BUILD_JOBS': '4',
           'testResultLines': re.findall(r'^test result:.*$', raw, re.M),
           'ownedPidTermCleanup': [event for event in events if event['event'] == 'TERM'],
           'timedOut': False, 'blocked': False}
(O / 'checks/hook-summary.json').write_text(json.dumps(summary, ensure_ascii=False, indent=2) + '\n')
with (O / 'README.md').open('a') as f:
    f.write(f'\n## 本地代码准备交付\n\n代码提交 `{head}`；该提交 staged tree 与 `precommit-invocation.json` 相同，正常 hook `pnpm check` PASS，RUST_TEST_THREADS=4、CARGO_BUILD_JOBS=4。原始输出 `checks/precommit-product.txt`，投影 `checks/hook-summary.json`。未推送、未合主线；整票继续 open。\n')
issue = W / '.scratch/durio-macos-v1/issues/63-checkpoint-restore.md'
s = issue.read_text()
marker = '## Independent boundary preparation（2026-11-06，保持 open）'
assert marker not in s
s = s.replace('Implementation commits: fa5887a9（宿主＋界面）、9b826429（补杀变异的用例，最终代码）；记录见其后的 docs 提交',
              f'Implementation commits: fa5887a9（宿主＋界面）、9b826429（原实施补测）、{head[:8]}（独立版本／恢复记录补测与测试接缝）；记录见各轮交付')
s += f'''

{marker}

本地代码提交：`{head}`，分支 `codex/p1-fix-63-sweep`，起点 `81d567df9ff66d88989f32e5e519c63c28eb76df`。交付：[sweep-2026-11-06](../deliveries/63-checkpoint-restore/sweep-2026-11-06/README.md)。没有改生产构建的恢复行为；只加 `cfg(test)` after_write 接缝与七个真实入口行为场景，保留 actual put/remove，所有旧变异行原字节不变。

- 验收 1 的独立预检部分：预检前父目录已只读时整批 Held，可写的其它项不先恢复。实际进程收束前置与新门控仍待最终整合核对，不由临时库 pending 字段代替。
- 验收 2、3、5：既有冲突／非 Git／删除重命名／缺失材料／部分失败场景在 38 项 Review/Restore scope 中通过；新增重命名写后读回交错，分别改变任一侧，观察真实磁盘、Unknown、持久恢复状态与归属不确定，未冒充整批恢复。
- 验收 4 的版本部分：五个同毫秒边界均有独立有效比较，旧接受失效与保存／恢复来源经实际 Review/Restore/Editor 入口证明。未扩大为原生／真实模型或所有 Verification 接受。
- 71 个归属位点完成盘点：67 个有实际失败证据（适用复用与 canonical），4 个编译无效；原五个同毫秒存活和初批两个新存活全部保留，追加补测后无未解释存活。具体逐点出处见 `checks/final-site-summary.json`。
- 38 项最终基线、恢复检查通过；正常代码提交 hook `pnpm check` PASS（RUST_TEST_THREADS=4，原始 `checks/precommit-product.txt`）。产品恢复模块 CRAP 全部 < 10，write 8.4／最高 placement 9.2，dryer 无重复；新增／改动测试辅助函数 CC ≤ 2。
- 首次无效运行保留：两次测试枚举参数错误、新测试字段 E0609、LLVM 导出父目录缺失（38 测试已过，只复用现有 profile 重新导出）。均未伪称 RED 或变异杀死；原 TDD 偏差和原关闭记录保留。
- 无新迁移、无协议／共享产品接口变化。共享文件为 restore.rs 的测试接缝及 restore/tests.rs；72 的 result guard／持久恢复不在本树修改，最终 merger 处理 selected/review 边界相容性。
- 本轮为独立边界准备交付；State 继续 open，认领保留。59 收束前置、72 新守卫相容性与整票接受在最终整合时核对。未推送、未写 GitHub、未合主线，未运行真实模型、Keychain、签名、TCC 或原生 app。
'''
issue.write_text(s)
with (O / 'LOG.md').open('a') as f:
    f.write(f'- 本地代码提交 `{head}`，staged tree 与实际提交一致，正常 pnpm check PASS（RUST_TEST_THREADS=4）；原始输出和监督身份保留。只补责任票与本交付记录，State继续open，等待最终merger核对59/72。\n')
print(head)
