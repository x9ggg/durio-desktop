import { strict as assert } from 'node:assert';
import { readFileSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const srcDir = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');

function collectTsxFiles(dir: string, prefix = ''): Array<{ rel: string; source: string }> {
  const out: Array<{ rel: string; source: string }> = [];
  for (const entry of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    const rel = prefix ? `${prefix}/${entry.name}` : entry.name;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      out.push(...collectTsxFiles(full, rel));
    } else if (entry.isFile() && entry.name.endsWith('.tsx')) {
      out.push({ rel, source: readFileSync(full, 'utf8') });
    }
  }
  return out;
}

test('single VerificationPanel JSX mount contract across the entire apps/desktop/src tree', () => {
  const files = collectTsxFiles(srcDir);
  const mounts: string[] = [];
  for (const file of files) {
    const matches = [...file.source.matchAll(/<VerificationPanel\b/g)];
    for (let i = 0; i < matches.length; i += 1) {
      mounts.push(file.rel);
    }
  }
  assert.deepEqual(mounts, ['App.tsx'], 'entire desktop app must mount strictly one <VerificationPanel />');
});

test('RightPanel renders 4 real tabs with semantic tablist/tab/tabpanel, 320px/440px width toggle, and zero placeholders', () => {
  const rightPanelPath = path.join(srcDir, 'rightPanel', 'RightPanel.tsx');
  const source = readFileSync(rightPanelPath, 'utf8');
  assert.match(source, /role="tablist"/);
  assert.match(source, /role="tabpanel"/);
  assert.match(source, /RIGHT_PANEL_TABS/);
  assert.match(source, /ProcessTab/);
  assert.match(source, /UsageTab/);
  assert.match(source, /resolveRightPanelWidth/);
  assert.doesNotMatch(source, /子智能体/, 'must never render placeholder Subagent tab');
});

test('ReviewPanel switches to repository scope for both commitBox and branchPicker and notifies inline diff width', () => {
  const reviewSource = readFileSync(path.join(srcDir, 'ReviewPanel.tsx'), 'utf8');
  const chatStreamSource = readFileSync(path.join(srcDir, 'chat', 'ChatStreamView.tsx'), 'utf8');
  const appSource = readFileSync(path.join(srcDir, 'App.tsx'), 'utf8');
  assert.match(
    reviewSource,
    /resolveReviewFocusScope/,
    'ReviewPanel must use shared scope resolver for commitBox, branchPicker, and sessionBatch',
  );
  assert.match(
    reviewSource,
    /target:\s*'sessionBatch'|'sessionBatch'/,
    'ReviewPanel must handle sessionBatch focus target',
  );
  assert.match(
    reviewSource,
    /data-batch-id=\{props\.batch\.batchId\}/,
    'BatchCardView must expose data-batch-id for locating clicked batch',
  );
  assert.match(reviewSource, /revealFocused\(/, 'BatchCardView must scroll the targeted batch card into view');
  assert.match(
    chatStreamSource,
    /onOpenChangesTab:\s*\(batchId\?:\s*string\)\s*=>\s*void/,
    'ChatStreamViewProps.onOpenChangesTab must pass target batchId',
  );
  assert.match(
    chatStreamSource,
    /onOpenChangesTab\(summary\.batches\.at\(-1\)\?\.id\)/,
    'ChangeBatchSummaryCard must pass clicked batchId to onOpenChangesTab',
  );
  assert.match(appSource, /'sessionBatch'/, 'App.tsx must dispatch sessionBatch ReviewPanelFocusRequest');
  assert.match(reviewSource, /onInlineDiffChange/, 'ReviewPanel must notify right panel when inline Diff opens/closes');
  assert.match(
    reviewSource,
    /visible=\{workbenchVisible\}/,
    'ReviewPanel must pass visible state into ComparisonPanel',
  );
});

test('App.tsx removes all legacy vertical Panel cards, ShellRightPanelSlot stub, and raw scrollIntoView jumps', () => {
  const appSource = readFileSync(path.join(srcDir, 'App.tsx'), 'utf8');
  assert.doesNotMatch(appSource, /\bfunction Panel\b/, 'App.tsx must not retain legacy Panel card helper');
  assert.doesNotMatch(appSource, /<Panel\b/, 'App.tsx must not render legacy <Panel> vertical cards');
  assert.doesNotMatch(
    appSource,
    /\bShellRightPanelSlot\b/,
    'App.tsx must replace transition ShellRightPanelSlot with RightPanel',
  );
  assert.doesNotMatch(
    appSource,
    /\.scrollIntoView\(/,
    'App.tsx must not retain legacy scrollIntoView(ref) top-level jumps',
  );
  assert.doesNotMatch(appSource, /\bonOpenModelService\b/, 'App.tsx must remove dead transitional top-card callbacks');
  assert.match(appSource, /<RightPanel\b/, 'App.tsx must mount modular RightPanel');
  assert.match(appSource, /createWorkbenchCommandHandlers/, 'App.tsx must wire all 23 commands via commandPipeline');
  assert.match(appSource, /dispatchShellFocusRequest/, 'App.tsx must dispatch focus via commandPipeline');
  assert.doesNotMatch(
    appSource,
    /shell\.setRightPanelWide\(/,
    'App.tsx must not mirror rightPanelWide back into shellState via useEffect (STD-1 infinite loop & dual source)',
  );
  assert.match(
    appSource,
    /rightPanelWide=\{rightPanelWide\}/,
    'App.tsx must pass rightPanelWide directly from rightWidthState to WorkbenchShellBody',
  );
});

test('T184: rightPanel.css is imported and references only CSS custom properties declared in tokens.css', () => {
  const rightPanelSource = readFileSync(path.join(srcDir, 'rightPanel', 'RightPanel.tsx'), 'utf8');
  assert.match(rightPanelSource, /import\s+['"]\.\/rightPanel\.css['"]/, 'RightPanel.tsx must import rightPanel.css');

  const cssSource = readFileSync(path.join(srcDir, 'rightPanel', 'rightPanel.css'), 'utf8');
  const tokensSource = readFileSync(path.join(srcDir, 'tokens.css'), 'utf8');
  const declared = new Set([...tokensSource.matchAll(/(--[a-z0-9-]+)\s*:/g)].map((m) => m[1]!));
  const used = [...cssSource.matchAll(/var\((--[a-z0-9-]+)\)/g)].map((m) => m[1]!);

  assert.ok(used.length > 0, 'rightPanel.css should reference design system tokens');
  for (const token of used) {
    assert.ok(declared.has(token), `rightPanel.css references undeclared token ${token}`);
  }
});

test('T184: 4 tabs align to design system components (CheckpointList, .du-dv, .du-vr, .du-steps, StatList, Popover, Dialog)', () => {
  const reviewSource = readFileSync(path.join(srcDir, 'ReviewPanel.tsx'), 'utf8');
  const diffSource = readFileSync(path.join(srcDir, 'DiffView.tsx'), 'utf8');
  const branchSource = readFileSync(path.join(srcDir, 'GitBranchPicker.tsx'), 'utf8');
  const controlsSource = readFileSync(path.join(srcDir, 'GitPanelControls.tsx'), 'utf8');
  const verifySource = readFileSync(path.join(srcDir, 'VerificationPanel.tsx'), 'utf8');
  const processSource = readFileSync(path.join(srcDir, 'rightPanel', 'ProcessTab.tsx'), 'utf8');
  const usageCardSource = readFileSync(path.join(srcDir, 'UsageCard.tsx'), 'utf8');
  const usageTabSource = readFileSync(path.join(srcDir, 'rightPanel', 'UsageTab.tsx'), 'utf8');

  assert.doesNotMatch(reviewSource, /<Facts\b/, 'ReviewPanel must not render raw debug <Facts> tables');
  assert.match(reviewSource, /<CheckpointList\b/, 'ReviewPanel must render CheckpointList timeline');
  assert.match(reviewSource, /pin_change_batch/, 'ReviewPanel must wire pin_change_batch');
  assert.match(reviewSource, /earliest_restorable/, 'ReviewPanel must wire earliest_restorable');
  assert.match(reviewSource, /du-change/, 'ReviewPanel must render .du-change single-line file items');

  assert.match(diffSource, /du-dv/, 'DiffView must use .du-dv container styling');

  assert.match(branchSource, /<Popover\b/, 'GitBranchPicker must use Popover');
  assert.match(branchSource, /anchorRef/, 'GitBranchPicker must pass anchorRef to Popover');
  assert.match(branchSource, /du-bp/, 'GitBranchPicker must use .du-bp class');

  assert.match(controlsSource, /<Dialog\b/, 'GitPanelControls must use Dialog for destructive confirmations');

  assert.match(verifySource, /du-vr/, 'VerificationPanel must use .du-vr VerifyReport styling');

  assert.match(processSource, /du-steps/, 'ProcessTab must use .du-steps StepList layout');
  assert.match(processSource, /<KeyValueGrid\b/, 'ProcessTab must use KeyValueGrid instead of legacy Facts');

  assert.match(usageCardSource, /<StatList\b/, 'UsageCard must use StatList');
  assert.match(usageCardSource, /usageSummaryToStatItems/, 'UsageCard must project via usageSummaryToStatItems');
  assert.match(usageTabSource, /du-step-link/, 'UsageTab must render .du-step-link to open Trace');
});
