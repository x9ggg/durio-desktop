import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (name: string) => readFileSync(new URL(name, import.meta.url), 'utf8');

test('L-2: GitCommitBox uses only theme text tokens declared in styles.css (never nonexistent text-warn)', () => {
  const component = read('./GitCommitBox.tsx');
  const styles = read('./styles.css');

  assert.doesNotMatch(component, /\btext-warn\b/, 'text-warn is not a declared theme token');

  const themeColors = new Set([...styles.matchAll(/--color-([a-z0-9-]+)\s*:/g)].map((m) => m[1]!));
  const nonColorTextUtilities = new Set(['xs', 'sm', 'base', 'lg', 'xl', 'left', 'center', 'right', 'wrap', 'nowrap']);
  const textClasses = [...component.matchAll(/\btext-([a-z0-9-]+)\b/g)].map((m) => m[1]!);

  for (const token of textClasses) {
    assert.ok(
      themeColors.has(token) || nonColorTextUtilities.has(token),
      `GitCommitBox.tsx uses undeclared text class text-${token}`,
    );
  }
  assert.match(
    component,
    /<p role="status" className="[^"]*\btext-active\b[^"]*">\s*\{view\.pending\}/,
    'pending review warning should use theme token text-active',
  );
});
