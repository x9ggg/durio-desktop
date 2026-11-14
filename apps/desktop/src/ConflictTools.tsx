import { CONFLICT_CHOICES, type ConflictBuffer } from './conflictView.ts';
import type { MonacoBinding } from './monacoBinding.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-50';

/** 块识别、数量与可用性来自缓冲视图；组件仅呈现并转交用户动作。 */
export function ConflictTools({ buffer, binding }: { buffer: ConflictBuffer | undefined; binding: MonacoBinding }) {
  if (!buffer) return null;
  return <ConflictToolsBody buffer={buffer} binding={binding} />;
}

function ConflictToolsBody({ buffer, binding }: { buffer: ConflictBuffer; binding: MonacoBinding }) {
  const { view } = buffer;
  return (
    <section
      hidden={!view.hasMarkers}
      aria-label="缓冲中的合并冲突"
      className="flex flex-col gap-2 rounded-md bg-subtle px-3 py-2 text-xs"
    >
      <div className="flex flex-wrap items-center gap-2">
        <span role="status" className="text-primary">
          {view.count}
        </span>
        <button
          type="button"
          className={BUTTON}
          disabled={!view.blocks.length}
          onClick={() => binding.navigateConflict('previous')}
        >
          上一处
        </button>
        <button
          type="button"
          className={BUTTON}
          disabled={!view.blocks.length}
          onClick={() => binding.navigateConflict('next')}
        >
          下一处
        </button>
        <span className="text-muted">当前更改与传入更改分别高亮；取舍后需要保存，可用 ⌘Z 撤销。</span>
      </div>
      <p hidden={view.blocks.length > 0} className="text-active">
        仍含冲突标记；片段不完整或格式异常，请手动编辑。
      </p>
      {view.blocks.map((block) => (
        <div key={block.start} className="flex flex-wrap items-center gap-2">
          <button type="button" className={BUTTON} onClick={() => binding.revealConflict(block)}>
            第 {block.line} 行
          </button>
          {CONFLICT_CHOICES.map(({ choice, label }) => (
            <button
              key={choice}
              type="button"
              className={BUTTON}
              disabled={!buffer.editable}
              onClick={() => binding.resolveConflict(buffer, block, choice)}
              aria-label={`第 ${block.line} 行：${label}`}
            >
              {label}
            </button>
          ))}
        </div>
      ))}
    </section>
  );
}
