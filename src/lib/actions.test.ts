import { describe, expect, test } from 'vitest';
import { parseAction, resolveAction, describeActionId } from './actions';

describe('parseAction', () => {
  test('plain action id', () => {
    expect(parseAction('new_tab')).toEqual({ base: 'new_tab' });
  });

  test('parametric action id', () => {
    expect(parseAction('switch_tab:3')).toEqual({ base: 'switch_tab', arg: '3' });
  });

  test('parametric with empty arg', () => {
    expect(parseAction('new_tab:')).toEqual({ base: 'new_tab', arg: '' });
  });

  test('preserves colons in arg after the first', () => {
    expect(parseAction('open_url:http://x.com')).toEqual({
      base: 'open_url',
      arg: 'http://x.com'
    });
  });
});

describe('resolveAction aliases', () => {
  test('aliases resolve to canonical ids', () => {
    expect(resolveAction('split_horizontal')).toBe('split_h');
    expect(resolveAction('command_palette')).toBe('palette_open');
    expect(resolveAction('find')).toBe('search');
    expect(resolveAction('open_settings')).toBe('open_config');
    expect(resolveAction('settings')).toBe('open_config');
  });

  test('unknown ids pass through unchanged', () => {
    expect(resolveAction('something_new')).toBe('something_new');
  });

  test('parametric ids are NOT split by resolveAction', () => {
    expect(resolveAction('switch_tab:3')).toBe('switch_tab:3');
  });
});

describe('describeActionId', () => {
  test('plain id → action label', () => {
    expect(describeActionId('close_pane')).toBe('Close Pane');
  });

  test('integer arg → "<label> — <1-based>"', () => {
    expect(describeActionId('switch_tab:0')).toBe('Switch Tab — 1');
    expect(describeActionId('switch_tab:8')).toBe('Switch Tab — 9');
  });

  test('profile arg → "<label> — <profile label>"', () => {
    expect(describeActionId('new_tab:powershell')).toBe('New Tab — Windows PowerShell 5.1');
    expect(describeActionId('new_tab:cmd')).toBe('New Tab — Command Prompt');
  });

  test('alias resolves before describe', () => {
    expect(describeActionId('command_palette')).toBe('Open Command Palette');
  });

  test('unknown action id passes through', () => {
    expect(describeActionId('what_is_this')).toBe('what_is_this');
  });

  test('unknown profile arg → "<label> — <arg>"', () => {
    expect(describeActionId('new_tab:tokyonight')).toBe('New Tab — tokyonight');
  });
});
