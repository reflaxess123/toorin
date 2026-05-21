import { describe, expect, test } from 'vitest';
import { themes, getTheme } from './index';

describe('themes registry', () => {
  test('every theme has all required cssVars keys', () => {
    const reference = Object.keys(themes.dark.cssVars).sort();
    for (const [name, t] of Object.entries(themes)) {
      const keys = Object.keys(t.cssVars).sort();
      expect(keys, `${name} cssVars should match dark theme keys`).toEqual(reference);
    }
  });

  test('every theme has a matching `name` field', () => {
    for (const [name, t] of Object.entries(themes)) {
      expect(t.name).toBe(name);
    }
  });

  test('every theme has a label', () => {
    for (const [name, t] of Object.entries(themes)) {
      expect(t.label, `${name} should have a label`).toBeTruthy();
    }
  });

  test('getTheme returns dark for unknown name', () => {
    expect(getTheme('does-not-exist').name).toBe('dark');
  });
});
