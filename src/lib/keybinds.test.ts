import { describe, expect, test } from 'vitest';
import { eventToCombo } from './keybinds';

function ev(code: string, mods: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return {
    code,
    ctrlKey: false,
    shiftKey: false,
    altKey: false,
    metaKey: false,
    ...mods
  } as KeyboardEvent;
}

describe('eventToCombo', () => {
  test('single letter via Key* code (RU-layout safe)', () => {
    expect(eventToCombo(ev('KeyT', { ctrlKey: true, shiftKey: true }))).toBe('ctrl+shift+t');
  });

  test('digit row', () => {
    expect(eventToCombo(ev('Digit1', { altKey: true }))).toBe('alt+1');
  });

  test('comma key', () => {
    expect(eventToCombo(ev('Comma', { ctrlKey: true }))).toBe('ctrl+,');
  });

  test('tab combo', () => {
    expect(eventToCombo(ev('Tab', { ctrlKey: true }))).toBe('ctrl+tab');
    expect(eventToCombo(ev('Tab', { ctrlKey: true, shiftKey: true }))).toBe('ctrl+shift+tab');
  });

  test('pure modifier press returns empty', () => {
    expect(eventToCombo(ev('ControlLeft', { ctrlKey: true }))).toBe('');
  });

  test('arrow keys map to short names', () => {
    expect(eventToCombo(ev('ArrowUp'))).toBe('up');
    expect(eventToCombo(ev('ArrowDown', { altKey: true }))).toBe('alt+down');
  });

  test('function keys lowercased', () => {
    expect(eventToCombo(ev('F11'))).toBe('f11');
  });
});
