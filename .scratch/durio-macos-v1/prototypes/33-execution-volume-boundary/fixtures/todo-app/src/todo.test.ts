import { describe, expect, it } from 'vitest';
import { reduce } from './todo';
describe('todo reducer', () => {
  it('adds, toggles and removes', () => {
    let s = reduce([], { type: 'add', text: 'a' });
    s = reduce(s, { type: 'add', text: 'b' });
    expect(s.map((t) => t.text)).toEqual(['a', 'b']);
    s = reduce(s, { type: 'toggle', id: 1 });
    expect(s[0].done).toBe(true);
    s = reduce(s, { type: 'remove', id: 1 });
    expect(s).toHaveLength(1);
  });
});
