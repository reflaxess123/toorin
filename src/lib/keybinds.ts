import { config } from '$lib/stores/config.svelte';
import { palette } from '$lib/stores/palette.svelte';
import { search } from '$lib/stores/search.svelte';
import { executeAction } from '$lib/actions';

const MODIFIER_CODES = new Set([
  'ControlLeft',
  'ControlRight',
  'ShiftLeft',
  'ShiftRight',
  'AltLeft',
  'AltRight',
  'MetaLeft',
  'MetaRight',
  'OSLeft',
  'OSRight'
]);

function codeToKey(code: string): string | null {
  if (MODIFIER_CODES.has(code)) return null;

  if (code.startsWith('Key')) return code.slice(3).toLowerCase();
  if (code.startsWith('Digit')) return code.slice(5);

  if (code.startsWith('Numpad')) {
    const suffix = code.slice(6);
    if (/^\d$/.test(suffix)) return `num${suffix}`;
    return `num${suffix.toLowerCase()}`;
  }

  if (/^F\d+$/.test(code)) return code.toLowerCase();

  switch (code) {
    case 'Tab':
      return 'tab';
    case 'Space':
      return 'space';
    case 'Escape':
      return 'escape';
    case 'Enter':
      return 'enter';
    case 'Backspace':
      return 'backspace';
    case 'Delete':
      return 'delete';
    case 'Insert':
      return 'insert';
    case 'Home':
      return 'home';
    case 'End':
      return 'end';
    case 'PageUp':
      return 'pageup';
    case 'PageDown':
      return 'pagedown';
    case 'ArrowUp':
      return 'up';
    case 'ArrowDown':
      return 'down';
    case 'ArrowLeft':
      return 'left';
    case 'ArrowRight':
      return 'right';
    case 'Minus':
      return '-';
    case 'Equal':
      return '=';
    case 'BracketLeft':
      return '[';
    case 'BracketRight':
      return ']';
    case 'Semicolon':
      return ';';
    case 'Quote':
      return "'";
    case 'Backquote':
      return '`';
    case 'Backslash':
      return '\\';
    case 'Comma':
      return ',';
    case 'Period':
      return '.';
    case 'Slash':
      return '/';
    default:
      return null;
  }
}

export function eventToCombo(e: KeyboardEvent): string {
  const key = codeToKey(e.code);
  if (!key) return '';

  const parts: string[] = [];
  if (e.ctrlKey) parts.push('ctrl');
  if (e.shiftKey) parts.push('shift');
  if (e.altKey) parts.push('alt');
  if (e.metaKey) parts.push('meta');
  parts.push(key);
  return parts.join('+');
}

export function lookupAction(e: KeyboardEvent): string | null {
  const combo = eventToCombo(e);
  if (!combo) return null;
  return config.current.keybinds[combo] ?? null;
}

export function handleGlobalKeydown(e: KeyboardEvent) {
  // Suppress hotkey matching while an IME composition is active. Russian /
  // CJK users mid-composition may press a key whose `e.code` would
  // otherwise resolve to a bound combo (e.g. KeyF while holding Ctrl),
  // stealing the keystroke from xterm. keyCode 229 covers older browsers
  // that don't set `isComposing` yet.
  if (e.isComposing || e.keyCode === 229) return;
  // Yield to modal overlays — without this, the document-capture listener
  // fires BEFORE the palette/search input handlers see the key. Alt+1,
  // Ctrl+Tab, Ctrl+F would otherwise execute behind the modal and yank
  // focus back to a terminal via focusTick. The modal's own keydown
  // handler still gets a turn after this returns.
  if (palette.open || search.open) return;
  const action = lookupAction(e);
  if (!action) return;
  if (executeAction(action)) {
    e.preventDefault();
    e.stopPropagation();
  }
}

// Re-export for backwards compatibility with anything that imported it here.
export { executeAction };
