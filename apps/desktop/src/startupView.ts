import type {
  IntegrityCheck,
  PreMigrationSnapshot,
  PreviousExit,
  SchemaChange,
  StartupPhase,
  StartupProgress,
  StartupReport,
  StoreStartup,
} from '@durio/protocol';
import { describeFailure } from './gatewayView.ts';
import { describeCheck, toolchainSummary } from './toolchainView.ts';

export type StepState = 'done' | 'warn' | 'failed' | 'skipped' | 'notReached';

export type StartupStep = { label: string; state: StepState; detail: string; children?: StartupStep[] };

export type FlatStartupStepRow = {
  readonly label: string;
  readonly state: StepState;
  readonly detail: string;
  readonly depth: number;
};

/** 将五步启动序列及其子步骤按深度优先平铺为表格行。 */
export function flattenStartupSteps(steps: readonly StartupStep[], depth = 0): FlatStartupStepRow[] {
  const rows: FlatStartupStepRow[] = [];
  for (const step of steps) {
    rows.push({ label: step.label, state: step.state, detail: step.detail, depth });
    if (step.children) {
      rows.push(...flattenStartupSteps(step.children, depth + 1));
    }
  }
  return rows;
}

export type StartupView = {
  /** 核心库未就绪：只显示本诊断，不进入主界面。 */
  blocked: boolean;
  /** 应用数据区目录（供启动恢复门禁呈现确切移旁路径）。 */
  dataArea: string;
  /** 宿主判定这个启动页提供迁移前快照恢复（票 115／152）。 */
  snapshotRestore: boolean;
  /** 宿主判定这个启动页提供从完整备份恢复（票 152）。 */
  fullBackupRestore: boolean;
  /** 宿主判定这个启动页提供新建空库（历史不可用）（票 152）。 */
  freshStoreReset: boolean;
  /** 存储空间不足或底层 I/O 阻止启动（非损坏；票 171），提示释放空间／排查后重试。 */
  storageRetryable: boolean;
  degraded: boolean;
  title: string;
  summary: string;
  /** 五个步骤按实际顺序，数据目录项下保留完整性、快照与迁移细节。 */
  steps: StartupStep[];
};

/** 启动进行中的一行状态（票 117）：迁移时写明阶段，迁移阶段另给「第 k 步／共 n 步」。 */
export function viewStartupProgress({ step, migration }: Extract<StartupProgress, { state: 'running' }>): string {
  if (migration?.kind === 'snapshot') return '阶段：保存迁移前快照…';
  if (migration?.kind === 'migrating') return `阶段：迁移 · 第 ${migration.step} 步／共 ${migration.of} 步…`;
  return STARTUP_PHASE[step];
}

const STARTUP_PHASE: Record<StartupPhase, string> = {
  data: '正在核对数据目录与核心库版本，必要时保存迁移前快照…',
  isolation: '正在执行隔离自检…',
  gateway: '正在启动 Gateway 并等待握手…',
  toolchain: '正在核对已登记的工具链…',
};

export function viewStartup(report: StartupReport): StartupView {
  const blocked = report.store.state !== 'ready';
  const checks = [isolationStep(report.isolation), gatewayStep(report.gateway), toolchainStep(report.toolchain)];
  const degraded = !blocked && checks.some((step) => step.state === 'failed');
  const store = headline(report);
  return {
    blocked,
    dataArea: report.dataArea,
    snapshotRestore: report.snapshotRestore,
    fullBackupRestore: report.fullBackupRestore,
    freshStoreReset: report.freshStoreReset,
    storageRetryable: report.store.state === 'storageUnavailable',
    degraded,
    title: degraded ? '降级模式' : store.title,
    summary: degraded ? `${store.summary}；仍可浏览历史与编辑文件。` : store.summary,
    steps: [
      { label: '单实例', state: 'done', detail: '已独占应用数据区' },
      {
        label: '数据目录与迁移',
        state: blocked ? 'failed' : 'done',
        detail: report.dataArea,
        children: storeSteps(report),
      },
      ...checks,
    ],
  };
}

function storeSteps(report: StartupReport): StartupStep[] {
  const exit: StartupStep =
    report.previousExit.kind === 'clean'
      ? { label: '上次退出', state: 'done', detail: '正常退出' }
      : report.previousExit.kind === 'corruptHalt'
        ? {
            label: '上次退出',
            state: 'warn',
            detail: `上次运行期间检测到核心库损坏并停写（退出标记 ${report.previousExit.marker}）`,
          }
        : { label: '上次退出', state: 'warn', detail: `上次未正常退出（退出标记 ${report.previousExit.marker}）` };
  const steps = [
    exit,
    integrityStep(report),
    versionStep(report.store),
    snapshotStep(report.store),
    migrationStep(report.store),
  ];
  // 票 129／151：快照或完整备份恢复后的第一次启动按撤销与清除账本重放了清除与撤权。
  if (report.ledgerReplay !== null) {
    steps.push({
      label: '撤销与清除账本',
      state: 'done',
      detail: `已按账本重放 ${report.ledgerReplay} 条撤销与清除`,
    });
  }
  return steps;
}

/** 失败（或未能进行）的那一步之后的各步。 */
const NOT_REACHED = '前一步未完成，没有进行';

function isolationStep(check: StartupReport['isolation']): StartupStep {
  const label = '隔离自检';
  if (!check) return { label, state: 'notReached', detail: NOT_REACHED };
  switch (check.state) {
    case 'passed':
      return { label, state: 'done', detail: '工作目录、主目录和 loopback 对照已通过' };
    case 'failed':
      return { label, state: 'failed', detail: check.detail };
    case 'pending':
      return { label, state: 'warn', detail: '正在执行隔离自检' };
  }
}

function gatewayStep(result: StartupReport['gateway']): StartupStep {
  const label = 'Gateway';
  if (!result) return { label, state: 'notReached', detail: NOT_REACHED };
  const attempts = `共 ${result.attempts} 次启动尝试`;
  return result.state === 'connected'
    ? { label, state: 'done', detail: `${attempts}；协议 v${result.protocolVersion}，Node ${result.nodeVersion}` }
    : { label, state: 'failed', detail: `${attempts}；${describeFailure(result.failure)}` };
}

function toolchainStep(result: StartupReport['toolchain']): StartupStep {
  const label = '工具链核对';
  if (!result) return { label, state: 'notReached', detail: NOT_REACHED };
  if (result.state === 'unavailable') return { label, state: 'failed', detail: result.detail };
  const summary = toolchainSummary(result.view);
  const problems = result.view.tools
    .filter((tool) => tool.check.state !== 'matches')
    .map((tool) => `${tool.registered.command} · ${describeCheck(tool.check).detail}`);
  const state = { ok: 'done', active: 'skipped', err: 'failed' } as const;
  return { label, state: state[summary.tone], detail: problems.length ? problems.join('；') : summary.detail };
}

function headline({ dataArea, store }: StartupReport): Pick<StartupView, 'title' | 'summary'> {
  if (store.state === 'ready') {
    switch (store.schema.kind) {
      case 'created':
        return { title: '已建立新的核心库', summary: `新数据区，核心库 v${store.schema.version}` };
      case 'current':
        return { title: '核心库已就绪', summary: `核心库 v${store.schema.version}，无需迁移` };
      case 'upgraded':
        return {
          title: '核心库已升级',
          summary: `v${store.schema.from} → v${store.schema.to}；升级前的核心库已保存为迁移前快照`,
        };
    }
  }
  if (store.state === 'storageUnavailable') {
    const title = store.kind === 'diskFull' ? '磁盘空间不足，启动已阻止' : '存储不可写或读取失败，启动已阻止';
    return {
      title,
      summary: `核心库未被判定为损坏，保持打开前的内容在 ${dataArea}/core.db；请释放所在卷的磁盘空间或排查存储访问后重新启动 durio 重试。`,
    };
  }
  const kept =
    store.state === 'damaged'
      ? `核心库保留在 ${dataArea}/core.db，不会自动重建`
      : `核心库保持打开前的内容，在 ${dataArea}/core.db`;
  return {
    title: '启动已阻止',
    summary: `${kept}；迁移前快照在 ${dataArea}/backups/；每次启动的结果追加在 ${dataArea}/logs/host.log`,
  };
}

function integrityStep({ previousExit, store }: StartupReport): StartupStep {
  const label = '完整性核对';
  switch (store.state) {
    case 'unreadable':
      return { label, state: 'notReached', detail: '无法打开核心库，未能核对' };
    case 'damaged':
      return {
        label,
        state: 'failed',
        detail: `检测到核心库损坏：${store.findings.join('；')}`,
      };
    case 'storageUnavailable':
      return store.integrity === 'passed'
        ? { label, state: 'done', detail: 'quick_check 通过' }
        : {
            label,
            state: 'failed',
            detail:
              store.kind === 'diskFull'
                ? `因磁盘空间不足未能完成检查（非核心库损坏）：${store.detail}`
                : `因底层存储 I/O 错误未能完成检查（非核心库损坏）：${store.detail}`,
          };
    default:
      return checked(store.integrity, previousExit);
  }
}

/** 异常退出后只有核心库文件还不存在（新数据区）时不核对。 */
function checked(integrity: IntegrityCheck, previousExit: PreviousExit): StartupStep {
  if (integrity === 'passed') return { label: '完整性核对', state: 'done', detail: 'quick_check 通过' };
  const why = previousExit.kind === 'clean' ? '上次正常退出' : '新数据区，还没有可核对的核心库';
  return { label: '完整性核对', state: 'skipped', detail: `${why}，未执行` };
}

function storageUnavailableVersionDetail(store: Extract<StoreStartup, { state: 'storageUnavailable' }>): StartupStep {
  return store.integrity === 'passed'
    ? { label: '核心库版本', state: 'failed', detail: store.detail }
    : { label: '核心库版本', state: 'notReached', detail: NOT_REACHED };
}

function versionStep(store: StoreStartup): StartupStep {
  const label = '核心库版本';
  switch (store.state) {
    case 'unreadable':
    case 'versionUnreadable':
      return { label, state: 'failed', detail: store.detail };
    case 'storageUnavailable':
      return storageUnavailableVersionDetail(store);
    case 'newerSchema':
      return {
        label,
        state: 'failed',
        detail: `核心库为 v${store.found}，本构建只支持到 v${store.supported}：拒绝打开，未写入`,
      };
    case 'snapshotFailed':
    case 'migrationFailed':
    case 'writeOpenFailed':
      return { label, state: 'done', detail: knownVersion(store.from, store.to) };
    case 'ready':
      return readySteps(store.schema).version;
    default:
      return { label, state: 'notReached', detail: NOT_REACHED };
  }
}

function knownVersion(from: number, to: number): string {
  return from === to ? `已是 v${to}` : `v${from}，需要升级到 v${to}`;
}

function snapshotStep(store: StoreStartup): StartupStep {
  const label = '迁移前快照';
  switch (store.state) {
    case 'snapshotFailed':
      return { label, state: 'failed', detail: `${store.detail}；没有开始迁移` };
    case 'migrationFailed':
    case 'writeOpenFailed':
      return store.snapshot ? saved(store.snapshot) : noSnapshot(store.from === store.to);
    case 'ready':
      return readySteps(store.schema).snapshot;
    default:
      return { label, state: 'notReached', detail: NOT_REACHED };
  }
}

function saved(snapshot: PreMigrationSnapshot): StartupStep {
  return {
    label: '迁移前快照',
    state: 'done',
    detail: `${snapshot.path}（v${snapshot.schemaVersion}，${snapshot.bytes} 字节，sha256 ${snapshot.sha256}）`,
  };
}

/** 没有快照的原因：已是本构建的版本无需迁移，或新数据区没有需要保护的数据。 */
function noSnapshot(current: boolean): StartupStep {
  return current
    ? { label: '迁移前快照', state: 'skipped', detail: '无需迁移，不做快照' }
    : { label: '迁移前快照', state: 'skipped', detail: '新数据区，没有需要保护的数据' };
}

function migrationStep(store: StoreStartup): StartupStep {
  const label = '迁移';
  switch (store.state) {
    case 'migrationFailed':
      return {
        label,
        state: 'failed',
        detail: `升到 v${store.failedVersion} 的迁移失败：${store.detail}；整个升级已回滚，核心库仍为 v${store.from}`,
      };
    case 'writeOpenFailed':
      return { label, state: 'failed', detail: `${store.detail}；没有开始迁移` };
    case 'ready':
      return readySteps(store.schema).migration;
    default:
      return { label, state: 'notReached', detail: NOT_REACHED };
  }
}

/** 核心库就绪时版本、快照、迁移三步的结果。 */
function readySteps(schema: SchemaChange): Record<'version' | 'snapshot' | 'migration', StartupStep> {
  switch (schema.kind) {
    case 'created':
      return {
        version: { label: '核心库版本', state: 'done', detail: `新数据区，建立 v${schema.version}` },
        snapshot: noSnapshot(false),
        migration: { label: '迁移', state: 'done', detail: `已建立 v${schema.version} 结构` },
      };
    case 'current':
      return {
        version: { label: '核心库版本', state: 'done', detail: `已是 v${schema.version}` },
        snapshot: noSnapshot(true),
        migration: { label: '迁移', state: 'skipped', detail: '无需迁移' },
      };
    case 'upgraded':
      return {
        version: { label: '核心库版本', state: 'done', detail: `v${schema.from}，需要升级到 v${schema.to}` },
        snapshot: saved(schema.snapshot),
        migration: { label: '迁移', state: 'done', detail: `v${schema.from} → v${schema.to}，在一个事务内完成` },
      };
  }
}

export type ExportNotice = { tone: 'ok' | 'active'; detail: string };

/** 诊断导出的结果提示：宿主返回 null 表示保存面板取消或没有交回路径，没有写出文件。 */
export function exportNotice(path: string | null): ExportNotice {
  if (path) return { tone: 'ok', detail: `已导出到 ${path}` };
  return {
    tone: 'active',
    detail:
      '未导出：保存面板已取消或没有返回保存位置，未写出文件。在「前往文件夹」里按 Return 会关闭整个保存面板；请双击候选目录后再存储。',
  };
}
