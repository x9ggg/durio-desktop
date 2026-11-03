import type {
  IntegrityCheck,
  PreMigrationSnapshot,
  PreviousExit,
  SchemaChange,
  StartupReport,
  StoreStartup,
} from '@durio/protocol';

export type StepState = 'done' | 'warn' | 'failed' | 'skipped' | 'notReached';

export type StartupStep = { label: string; state: StepState; detail: string };

export type StartupView = {
  /** 核心库未就绪：只显示本诊断，不进入主界面。 */
  blocked: boolean;
  title: string;
  summary: string;
  /** 启动步骤按实际顺序；失败之后的步骤为 notReached。 */
  steps: StartupStep[];
};

export function viewStartup(report: StartupReport): StartupView {
  const store = report.store;
  const blocked = store.state !== 'ready';
  const exit: StartupStep =
    report.previousExit.kind === 'clean'
      ? { label: '上次退出', state: 'done', detail: '正常退出' }
      : { label: '上次退出', state: 'warn', detail: `上次未正常退出（退出标记 ${report.previousExit.marker}）` };
  return {
    blocked,
    ...headline(report),
    steps: [
      exit,
      integrityStep(report),
      versionStep(store),
      snapshotStep(store),
      migrationStep(store),
      blocked
        ? { label: 'Gateway 与执行', state: 'notReached', detail: '启动已阻止：没有拉起 Gateway 与执行监督器' }
        : { label: 'Gateway 与执行', state: 'done', detail: '核心库已就绪，继续启动' },
    ],
  };
}

const NOT_REACHED = '前一步未完成，没有进行';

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
      return { label, state: 'failed', detail: `quick_check 发现问题：${store.findings.join('；')}` };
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

function versionStep(store: StoreStartup): StartupStep {
  const label = '核心库版本';
  switch (store.state) {
    case 'unreadable':
    case 'versionUnreadable':
      return { label, state: 'failed', detail: store.detail };
    case 'damaged':
      return { label, state: 'notReached', detail: NOT_REACHED };
    case 'newerSchema':
      return {
        label,
        state: 'failed',
        detail: `核心库为 v${store.found}，本构建只支持到 v${store.supported}：拒绝打开，未写入`,
      };
    case 'snapshotFailed':
    case 'migrationFailed':
      return { label, state: 'done', detail: `v${store.from}，需要升级到 v${store.to}` };
    case 'writeOpenFailed':
      return {
        label,
        state: 'done',
        detail: store.from === store.to ? `已是 v${store.to}` : `v${store.from}，需要升级到 v${store.to}`,
      };
    case 'ready':
      return readySteps(store.schema).version;
  }
}

function snapshotStep(store: StoreStartup): StartupStep {
  const label = '迁移前快照';
  switch (store.state) {
    case 'unreadable':
    case 'versionUnreadable':
    case 'damaged':
    case 'newerSchema':
      return { label, state: 'notReached', detail: NOT_REACHED };
    case 'snapshotFailed':
      return { label, state: 'failed', detail: `${store.detail}；没有开始迁移` };
    case 'migrationFailed':
    case 'writeOpenFailed':
      return store.snapshot ? saved(store.snapshot) : noSnapshot(store.from === store.to);
    case 'ready':
      return readySteps(store.schema).snapshot;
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
    case 'unreadable':
    case 'versionUnreadable':
    case 'damaged':
    case 'newerSchema':
    case 'snapshotFailed':
      return { label, state: 'notReached', detail: NOT_REACHED };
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
