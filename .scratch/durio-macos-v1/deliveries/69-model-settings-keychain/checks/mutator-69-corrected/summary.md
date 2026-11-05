# 票 69 修正口径变异复核与修复

分支 `codex/p1-fix-69-mutants`，基线 `f6fe8e5c`（集成分支 tip），代码提交 `54b2a734`。本目录全部为原始输出；脚本复制自协调者复核目录 `deliveries/p1-coordinator/mutator-sweep-1/scripts/`，只改了工作区路径、产出目录与位点文件（见各脚本首行注释）。

## 结论

票 69 改动行共 15 个变异位点。在 `54b2a734` 上用修正口径复跑，15 个全部 KILLED。协调者复核时的 3 个真存活都已用诚实的测试杀死，手工 `check:evidence compare` 确认。复核报告的 12 个 KILLED 按抽样规则全部手工复核，全部 KILLED，没有证伪。

## 口径

- mutator：`--no-coverage --mutate-all --timeout-factor 60 --max-workers 1 --lines <票 69 位点行>`。共享 `CARGO_TARGET_DIR=/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`，只增不删。测试命令外包 `cap.sh 900`，超过 900 s 时结束进程组并记 KILLED，与 mutator 自身的超时处理相同；本轮没有触发这个上限（输出中无「上限已到」）。durio-desktop 全量测试限 4 线程（`run2.py`）。启动命令与结果见 `scripts/queue.sh`、`queue.log`、`mutator-*.txt`。
- 位点：取自协调者的 `attrib-69.json`（HEAD `f6fe8e5c`），共 15 个，见 `sites.json`。keychain.rs 抽出接缝后，行号换算为 69→88、91→109、163→181。其余文件位点行号不变，因为 `model_settings.rs` 只在测试模块里加了用例。
- 手工复核用 `scripts/manual.py`。它借 mutator 自身的位点发现，在原地施加单个变异，由 `check:evidence run` 记录（phase `mutant`）；之后按原字节写回并 `touch`，再做 `check:evidence compare`。
- 抽样规则见 `scripts/pick.py`：SURVIVED／UNCOVERED 全部复核；KILLED 少于 10 个时全部复核，否则取首、中、尾 3 个。抽样输入是协调者复核的原始输出，结果见 `pick-from-sweep.txt`：model_settings 9 个 KILLED 加 1 个 SURVIVED，store 2 个，keychain 3 个。
- 全程未访问真实钥匙串：没有运行被忽略的真实探测用例，没有设置 `DURIO_KEYCHAIN_PROBE`，没有调用 `security`。

## 位点最终结论

| 文件                          | 位点                                              | 复核（f6fe8e5c） | 本轮 mutator（54b2a734） | 本轮手工 compare                                         |
| ----------------------------- | ------------------------------------------------- | ---------------- | ------------------------ | -------------------------------------------------------- |
| `model_settings.rs`           | 149 `\|\| -> &&`                                  | SURVIVED         | KILLED                   | KILLED（`userinfo-report.json`；`manual-desktop` 同判）  |
| `model_settings.rs`           | 149 `delete !`；165；166；181；189；190 ×4        | 9 KILLED         | 9 KILLED                 | 9/9 KILLED（`manual-desktop`）                           |
| `store/model_settings.rs`     | 44 `0 -> 1`；45 `1 -> 0`                          | 2 KILLED         | 2 KILLED                 | 2/2 KILLED（`manual-desktop`）                           |
| `crates/platform/keychain.rs` | 69→88 `!= -> ==`（`add_else_update`）             | SURVIVED         | KILLED                   | KILLED（`manual-keychain`）                              |
| `crates/platform/keychain.rs` | 91→109 `delete -`（`open_login_keychain`）        | SURVIVED         | KILLED                   | KILLED（`manual-keychain`）                              |
| `crates/platform/keychain.rs` | 163→181 `== -> !=`（`status`）                    | KILLED           | KILLED                   | KILLED（`manual-keychain`）                              |

三份 mutator 输出的耗时与开始时的负载：keychain 90 s（负载 26.5）；store 333 s（负载 14.3）；model_settings 913 s（负载 59.5）。

## 三个真存活的处置

1. **`check_base_url` 第 149 行 `|| -> &&`**：在 `invalid_settings_are_refused_with_the_field_and_nothing_is_written` 的表里加两条：只带用户名的 `https://user@…`，只带密码的 `https://:pw@…`。原有的 `user:pw` 条目保留，两者同时出现仍须被拒。
   - 证据顺序：先在「已加用例、未改实现」的工作区上记录通过基线（`userinfo-baseline`，PASS）。再施加 mutator 变异，`userinfo-mutant` 为 TEST_FAILED，`https://user@…` 被保存；`userinfo-compare.json` → `userinfo-report.json` 判 KILLED。
   - 补充一个手工变异：删去 `|| url.password().is_some()`。`password-only-mutant` 中 `https://:pw@…` 被保存，`password-only-report.json` 判 KILLED，说明只带密码的用例能独立起作用。
   - 被测行为原本就正确，缺的只是测试，所以这不是常规意义上的 RED，证据形式是「变异施加时测试失败」。
2. **`add_or_update` 第 69 行 `!= -> ==`**：把「先新建，只有已有同名项时才覆盖」的分支抽到 `add_else_update(add, update)`。两次 FFI 调用以闭包传入；`add_or_update` 只构造查询并调用它。覆盖用的字典仍只在需要覆盖时构造，行为不变。新增两个测试：
   - `an_item_that_already_exists_is_overwritten_and_the_overwrite_decides_the_result`：已有同名项时调用覆盖，结果取覆盖的状态；覆盖被拒时报 Denied。
   - `any_other_add_result_is_the_write_result_without_an_overwrite`：成功、-25293、-25308 三种结果都不覆盖，原样返回。
3. **`login_keychain` 第 91 行 `delete -`**：把「找不到主目录 → `Unavailable { code: -25294 }`」抽到 `open_login_keychain(path)`；`login_keychain()` 改为调用 `open_login_keychain(login_keychain_path())`。新测试 `without_an_account_home_the_login_keychain_is_unavailable_as_no_such_keychain` 传入 `Err(NotFound)`，不会走到 `SecKeychain::open`。

第 2、3 条是先改结构、后加测试。原代码没有可注入的接缝，不访问真实钥匙串就钉不住这两条行为。为确认改结构不改行为，keychain 单元测试在改前跑了一次（`keychain-before-seam`，9 项 PASS），改后又跑了一次（`manual-keychain/baseline`，12 项 PASS）。真实行为另有 A 的证据：探测在登录钥匙串上新建、读回、覆盖（重复项改为 update）、再读回、删除，见 `deliveries/69-model-settings-keychain/keychain-acceptance/runs/A-20261104T115055Z/`。

**仅由真实证据覆盖**：`copy_data`、`LoginKeychain::read`／`write`、`add_or_update` 里构造查询与两次 FFI 调用的闭包，以及 `login_keychain`／`open_login_keychain` 中 `SecKeychain::open` 的成功路径。这些代码里没有 mutator 位点，自动覆盖率为 0（见 `crapper-keychain.txt`），只能由真实钥匙串证明，A／B 的证据已覆盖。没有为它们写伪测试。

## 手工抽样结论

- `manual-desktop`：基线加 12 个变异，测试范围 `cargo test -p durio-desktop model_settings`（16 项），全部 KILLED。`killedBy` 都指向对应约束的用例：190 行的四个由 `a_credential_name_may_have_64_characters_but_not_65` 杀死，44／45 由 `saving_puts_the_credential_in_the_keychain_and_only_its_reference_in_the_store` 杀死。manual.py 按文件主名命名，`model_settings-44-*`、`model_settings-45-*` 实为 `store/model_settings.rs` 的变异，以对应 `.diff.txt` 为准。
- `manual-keychain`：基线加 3 个变异，测试范围 `cargo test -p durio-platform --lib keychain::`（12 项），全部 KILLED。
- 复核报告的 12 个 KILLED 没有被证伪。
- 抽样运行时 HEAD 为 `f6fe8e5c`，工作区带未提交的改动；这些改动随后原样提交为 `54b2a734`，提交前没有再改。

## 与原报告的差异

- `mutator-rust-1.txt`（旧口径：`--timeout-factor 3`，只跑 `model_settings model_service`）把 149 行 `|| -> &&` 记为 KILLED。修正口径复核证伪了这一结论（SURVIVED）。旧口径给出 KILLED 的原因可能是负载或超时，未查证。本轮补测试后，该位点 KILLED。
- `mutator-kc-rust.txt`（旧口径）把 keychain 三个位点都记为 KILLED。同期的 `mutator-kc-rust-manual.txt` 已显示 69、91 两行手工施加后测试全部通过，与修正口径复核一致。本轮补接缝与测试后，两行均为 KILLED。
- 190 行 `> -> >=` 在旧报告中已注明误报，并补过边界用例（`name-boundary-*`）。修正口径复核与本轮手工复核都判 KILLED。

## 其他检查

- `54b2a734` 的 pre-commit `pnpm check` PASS，其中 cargo durio-desktop 633 项通过、15 项忽略。输出见 `pre-commit-code/output.txt`，提交前的暂存树见 `staged-tree.txt`。
- crapper：keychain.rs 各函数 CRAP 不超过 6.0，新函数 `add_else_update` 2.0、`open_login_keychain` 2.1（`crapper-keychain.txt`）。第一次运行因 lcov 输出目录不存在，没有写出覆盖报告，这次无效运行保留在 `crapper-keychain-invalid-1.txt`。`model_settings.rs` 只改了测试、没有改生产函数，未单独测量。
- dryer：`dryer --threshold 0.8` 作用于两个改动文件，无候选（`dryer.txt`）。
