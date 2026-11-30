# `.scratch/` 历史原始交付产物归档说明（2026-11-30，Option A 无历史重写）

- **归档日期**：2026-11-30
- **来源提交**：`main` `453b25c40`（无 Git 历史重写，历史提交 SHA 全部保持不变）
- **归档范围**：`.scratch/durio-macos-v1/deliveries/` 下全部非 `.md` 原始文件，以及 `.scratch/` 下任何超过 `10 MiB` 的文件（均已包含在前述目录内，覆盖全部 36 个 `> 10 MiB` 的 `.rlib`／`.rmeta`／`.gz`／`.json` 文件、全部 1,330 张 `.png` 截图及历史变异／覆盖率原始输出）
- **保留范围**：`.scratch/` 下 100% 的 `.md` 文件（含全部 758 份交付目录 `README.md`／`RESULT.md`／总结、全部 `issues/*.md`、`README.md`、`SYNC.md`、`map.md`）以及 `.scratch/checks/` 等非 `deliveries/` 目录保持不动
- **本地归档位置**：`/Users/nineofour/Durio-artifacts/archive-20261130/`（保留相对路径 `.scratch/...`）
- **冷备完整 bundle**：`/Users/nineofour/Durio-artifacts/backups/durio-desktop-all-20261130.bundle`（SHA-256 `40d352fbaf03d6c76e50b1586d6f0f7eabd2a97406470aafa359dec822dc67b1`）

## 数量与校验摘要

- **归档文件数**：`38,983` 个文件
- **归档总字节数**：`2,063,740,362` 字节（`1,968.14 MiB` / `1.922 GiB`）
- **清单文件**：[`ARCHIVE-MANIFEST-20261130.sha256`](ARCHIVE-MANIFEST-20261130.sha256)
  - 大小：`7,455,140` 字节（`7.11 MiB`，低于 `10 MiB` 提交上限）
  - 清单自身 SHA-256：`08cd4731cf284e23f0012b10dd94a7696ab3ae8a55031401e43f1ec9c416d796`
- **归档前校验**：全部 `38,983` 个归档副本已逐文件核对字节长度与 SHA-256，与 `HEAD` Git blob 100% 一致。

## 核验与恢复命令

### 核验本地归档完整性

```bash
cd /Users/nineofour/Durio-artifacts/archive-20261130
shasum -a 256 -c /Users/nineofour/Durio-desktop/.scratch/durio-macos-v1/ARCHIVE-MANIFEST-20261130.sha256
```

### 按需恢复单个或全部文件

- 从本地归档目录直接复制回仓库相对路径：

  ```bash
  cp -p /Users/nineofour/Durio-artifacts/archive-20261130/<relative-path> /Users/nineofour/Durio-desktop/<relative-path>
  ```

- 或直接从 Git 历史读取（因为本次未改写历史）：

  ```bash
  git show 453b25c40:<relative-path>
  ```
