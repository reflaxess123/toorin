import { describe, expect, test } from 'vitest';
import { filterCommands } from './commands';

describe('filterCommands fuzzy filter', () => {
  test('empty query returns all visible commands', () => {
    const all = filterCommands('');
    expect(all.length).toBeGreaterThan(0);
    // Every command should have a non-empty label and exec.
    for (const cmd of all) {
      expect(cmd.label).toBeTruthy();
      expect(typeof cmd.exec).toBe('function');
    }
  });

  test('exact prefix scores highest', () => {
    // `new_tab` is parametric and surfaces as `new_tab:<profile>` rows only —
    // the bare action is hidden. The top hit for "new" should still be one of
    // those variants, not an unrelated command.
    const result = filterCommands('new');
    expect(result[0]?.id.startsWith('new_tab:')).toBe(true);
  });

  test('subsequence match still surfaces', () => {
    const result = filterCommands('ntab');
    const ids = result.map((c) => c.id);
    expect(ids.some((id) => id.startsWith('new_tab:'))).toBe(true);
  });

  test('no match returns empty list', () => {
    expect(filterCommands('zzzzzz_no_such_thing')).toEqual([]);
  });

  test('hidden actions are not surfaced', () => {
    const all = filterCommands('');
    // `palette_open` and `close_tab` are hidden=true.
    expect(all.find((c) => c.id === 'palette_open')).toBeUndefined();
    expect(all.find((c) => c.id === 'close_tab')).toBeUndefined();
  });
});
