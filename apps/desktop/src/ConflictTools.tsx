import { CONFLICT_CHOICES, type ConflictBuffer } from './conflictView.ts';
import type { MonacoBinding } from './monacoBinding.ts';
import { Button, Icon, Notice } from './ui/index.ts';

/** 块识别、数量与可用性来自缓冲视图；组件仅呈现并转交用户动作。 */
export function ConflictTools({ buffer, binding }: { buffer: ConflictBuffer | undefined; binding: MonacoBinding }) {
  if (!buffer) return null;
  return <ConflictToolsBody buffer={buffer} binding={binding} />;
}

function ConflictToolsBody({ buffer, binding }: { buffer: ConflictBuffer; binding: MonacoBinding }) {
  const { view } = buffer;
  return (
    <section hidden={!view.hasMarkers} aria-label="缓冲中的合并冲突" className="du-cf">
      <div className="du-cf-h">
        <Icon name="merge" size={14} />
        <span className="du-cf-t truncate" title={buffer.key}>
          {buffer.key}
        </span>
        <span role="status" className="du-cf-n">
          {view.count}
        </span>
        <Button
          size="sm"
          variant="ghost"
          disabled={!view.blocks.length}
          onClick={() => binding.navigateConflict('previous')}
        >
          上一个
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={!view.blocks.length}
          onClick={() => binding.navigateConflict('next')}
        >
          下一个
        </Button>
      </div>
      {view.blocks.length === 0 ? (
        <Notice flat tone="warn">
          仍含冲突标记；片段不完整或格式异常，请手动编辑。
        </Notice>
      ) : (
        <>
          {view.blocks.map((block) => (
            <div key={block.start} className="du-cf-f flex-wrap">
              <Button size="sm" variant="ghost" onClick={() => binding.revealConflict(block)}>
                第 {block.line} 行
              </Button>
              {CONFLICT_CHOICES.map(({ choice, label }) => (
                <Button
                  key={choice}
                  size="sm"
                  disabled={!buffer.editable}
                  onClick={() => binding.resolveConflict(buffer, block, choice)}
                  aria-label={`第 ${block.line} 行：${label}`}
                >
                  {label}
                </Button>
              ))}
            </div>
          ))}
          <p className="du-cf-note px-3.5 pb-2.5 text-xs">取舍后需保存（⌘S），可用 ⌘Z 撤销。</p>
        </>
      )}
    </section>
  );
}
