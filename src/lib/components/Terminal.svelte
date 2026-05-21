<script lang="ts">
  import { onMount } from 'svelte';
  import { listen, type UnlistenFn } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { Terminal } from '@xterm/xterm';
  import { WebglAddon } from '@xterm/addon-webgl';
  import { FitAddon } from '@xterm/addon-fit';
  import { SearchAddon } from '@xterm/addon-search';
  import { WebLinksAddon } from '@xterm/addon-web-links';
  import { Unicode11Addon } from '@xterm/addon-unicode11';
  import '@xterm/xterm/css/xterm.css';

  import { config } from '$lib/stores/config.svelte';
  import { tabs } from '$lib/stores/tabs.svelte';
  import { theme } from '$lib/stores/theme.svelte';
  import { search } from '$lib/stores/search.svelte';
  import { getTheme } from '$lib/themes';
  import { lookupAction } from '$lib/keybinds';
  import { api } from '$lib/tauri';
  import { findProfile, DEFAULT_PROFILE_ID } from '$lib/profiles';

  type Props = { tabId: string; leafId: string; profileId?: string };
  let { tabId, leafId, profileId = DEFAULT_PROFILE_ID }: Props = $props();

  let container: HTMLDivElement;
  let term: Terminal;
  let fit: FitAddon;
  let webglAddon: WebglAddon | null = null;
  let ptyId: string | null = null;
  let unlistenData: UnlistenFn | null = null;
  let unlistenExit: UnlistenFn | null = null;
  let unlistenWarning: UnlistenFn | null = null;
  let unlistenScaleFactor: UnlistenFn | null = null;
  let resizeObserver: ResizeObserver | null = null;
  let visibilityObserver: IntersectionObserver | null = null;
  let disposeData: { dispose: () => void } | null = null;
  let disposeResize: { dispose: () => void } | null = null;
  let exited = false;
  let unmounted = false;
  // Module-level cache of `getCurrentWindow()` — saves creating a new proxy
  // per Terminal mount.
  const appWindow = getCurrentWindow();

  function createPtyId() {
    return globalThis.crypto?.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(16).slice(2)}`;
  }

  function clearListeners() {
    unlistenData?.();
    unlistenExit?.();
    unlistenWarning?.();
    unlistenData = null;
    unlistenExit = null;
    unlistenWarning = null;
  }

  function clearDataResize() {
    disposeData?.dispose();
    disposeResize?.dispose();
    disposeData = null;
    disposeResize = null;
  }

  function loadWebgl() {
    if (!term || webglAddon) return;
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => {
        webgl.dispose();
        if (webglAddon === webgl) webglAddon = null;
      });
      term.loadAddon(webgl);
      webglAddon = webgl;
    } catch (err) {
      console.warn('[toorin] WebGL renderer failed, staying on canvas:', err);
      webglAddon = null;
    }
  }

  function unloadWebgl() {
    if (!webglAddon) return;
    try {
      webglAddon.dispose();
    } catch {
      /* already disposed */
    }
    webglAddon = null;
  }

  let writeErrorWarned = false;
  /** Wrapped write — xterm throws if called after term.dispose(). */
  function safeWrite(s: string) {
    try {
      term?.write(s);
    } catch (e) {
      if (!writeErrorWarned) {
        // Surface once so xterm regressions aren't completely silent during
        // development, but don't spam console for transient races.
        writeErrorWarned = true;
        console.warn('[toorin] xterm write failed (subsequent failures hidden):', e);
      }
    }
  }

  // RAF-paced write queue. A 256KB `cat large.log` arrives in one event;
  // pushing that straight into xterm parses synchronously and freezes the
  // cursor for 80–120ms. Drain at 32KB per frame instead so input stays
  // responsive while big bursts paint smoothly.
  const WRITE_CHUNK = 32 * 1024;
  let writeQueue: string[] = [];
  let writeScheduled = false;
  function pumpWrites() {
    writeScheduled = false;
    if (!term || unmounted) {
      writeQueue.length = 0;
      return;
    }
    let remaining = WRITE_CHUNK;
    while (writeQueue.length && remaining > 0) {
      const head = writeQueue[0];
      if (head.length <= remaining) {
        safeWrite(head);
        remaining -= head.length;
        writeQueue.shift();
      } else {
        safeWrite(head.slice(0, remaining));
        writeQueue[0] = head.slice(remaining);
        remaining = 0;
      }
    }
    if (writeQueue.length) {
      writeScheduled = true;
      requestAnimationFrame(pumpWrites);
    }
  }
  function enqueueWrite(s: string) {
    writeQueue.push(s);
    if (!writeScheduled) {
      writeScheduled = true;
      requestAnimationFrame(pumpWrites);
    }
  }

  function themeFromConfig() {
    const cfg = config.current;
    const t = getTheme(theme.current);
    // Single getComputedStyle pass — calling getPropertyValue 4×in a row
    // forces 4 style-recalcs in some Chromium builds. Read once, destructure.
    const css = getComputedStyle(document.documentElement);
    const bg = css.getPropertyValue('--bg').trim();
    const fg = css.getPropertyValue('--fg').trim();
    const accent = css.getPropertyValue('--accent').trim();
    return {
      ...t.xterm,
      background: cfg.background ?? bg ?? t.xterm.background ?? '#0e0e11',
      foreground: cfg.foreground ?? fg ?? t.xterm.foreground ?? '#fafafa',
      cursor: cfg['cursor-color'] ?? cfg.accent ?? accent ?? t.xterm.cursor ?? '#d9ff42',
      cursorAccent: bg ?? t.xterm.cursorAccent ?? '#0e0e11',
      selectionBackground: t.selectionBackground
    };
  }

  // Order matters: configured family first, then JetBrainsMono Nerd Font
  // variants, vanilla JBM, then Cascadia/Consolas. Vanilla JBM is BEFORE
  // Cascadia to avoid column drift if user has JBM but not the Nerd patch.
  const FONT_FALLBACK =
    '"JetBrainsMono NFM", "JetBrainsMono NF", "JetBrainsMono Nerd Font Mono", "JetBrainsMono Nerd Font", "JetBrains Mono", "Cascadia Mono", "Consolas", ui-monospace, monospace';

  let fitScheduled = false;
  function scheduleFit() {
    if (fitScheduled) return;
    fitScheduled = true;
    requestAnimationFrame(() => {
      fitScheduled = false;
      try {
        fit?.fit();
      } catch {
        /* container detached */
      }
    });
  }

  onMount(() => {
    const cfg = config.current;

    (async () => {
      const initialTheme = getTheme(theme.current);
      term = new Terminal({
        fontFamily: `"${cfg['font-family']}", ${FONT_FALLBACK}`,
        letterSpacing: 0,
        fontSize: cfg['font-size'],
        lineHeight: cfg['line-height'],
        cursorBlink: cfg['cursor-blink'],
        cursorStyle: cfg['cursor-style'],
        cursorWidth: 2,
        scrollback: cfg.scrollback,
        allowProposedApi: true,
        allowTransparency: true,
        macOptionIsMeta: true,
        // WebGL renderer skips subpixel AA. On light we bump to Semibold
        // (600) — Bold (700) looks too "stamped" and high-contrast-boost
        // made edges aliased/sharp. minimumContrastRatio=1 (no boost)
        // lets the AA gradient breathe; theme already guarantees ≥14:1
        // contrast on the base palette.
        fontWeight: initialTheme.mode === 'light' ? 500 : 400,
        fontWeightBold: 700,
        minimumContrastRatio: 1,
        drawBoldTextInBrightColors: initialTheme.mode !== 'light',
        theme: themeFromConfig()
      });

      fit = new FitAddon();
      term.loadAddon(fit);

      const searchAddon = new SearchAddon();
      term.loadAddon(searchAddon);
      search.registerAddon(leafId, searchAddon);

      term.loadAddon(
        new WebLinksAddon(async (event, uri) => {
          event.preventDefault();
          try {
            await api.openUrl(uri);
          } catch (err) {
            // Surface unsupported-scheme errors (file://, ftp://) to the
            // terminal instead of swallowing in console.
            const msg = typeof err === 'string' ? err : String(err);
            safeWrite(`\r\n\x1b[33m[toorin] cannot open link: ${msg}\x1b[0m\r\n`);
          }
        })
      );

      const u11 = new Unicode11Addon();
      term.loadAddon(u11);
      term.unicode.activeVersion = '11';

      term.attachCustomKeyEventHandler((event) => {
        if (event.type !== 'keydown') return true;

        // Windows Terminal / iTerm parity: Ctrl+C copies the selection if
        // one exists, otherwise falls through to xterm which sends SIGINT.
        // Power-users on Windows expect this — pure Ctrl+C-as-SIGINT is
        // surprising when there's text highlighted on screen.
        if (
          event.ctrlKey &&
          !event.shiftKey &&
          !event.altKey &&
          event.code === 'KeyC' &&
          term.hasSelection()
        ) {
          const sel = term.getSelection();
          if (sel) {
            navigator.clipboard.writeText(sel).catch((err) => {
              // Clipboard API can reject in sandboxed contexts / when the
              // webview lost focus mid-keypress. User just pressed Ctrl+C
              // expecting a copy — without surfacing this they'd assume
              // it worked and paste stale clipboard contents elsewhere.
              console.warn('[toorin] clipboard copy failed:', err);
              safeWrite(`\r\n\x1b[33m[toorin] copy failed: ${err}\x1b[0m\r\n`);
            });
            return false; // suppress SIGINT
          }
        }

        // Ctrl+V (no shift) pastes — xterm's built-in is Ctrl+Shift+V, but
        // Windows Terminal users have Ctrl+V muscle memory. Ctrl+Shift+V
        // still works because xterm handles it natively when we return true.
        if (
          event.ctrlKey &&
          !event.shiftKey &&
          !event.altKey &&
          event.code === 'KeyV'
        ) {
          navigator.clipboard
            .readText()
            .then((text) => {
              if (text) term.paste(text);
            })
            .catch((err) => {
              console.warn('[toorin] clipboard paste failed:', err);
              safeWrite(`\r\n\x1b[33m[toorin] paste failed: ${err}\x1b[0m\r\n`);
            });
          return false;
        }

        return lookupAction(event) === null;
      });

      term.open(container);

      // WebGL renderer skips subpixel antialiasing — on light backgrounds
      // dark glyphs on white look sharp / aliased. Canvas renderer (xterm
      // default after addon dispose) has subpixel AA via the browser's
      // 2D canvas APIs. So: WebGL on dark for speed, plain canvas on
      // light for legibility. We dispose/load on every theme change in
      // the $effect below.
      if (initialTheme.mode === 'dark') {
        loadWebgl();
      }

      // Let xterm measure the container before sampling term.cols/rows.
      await new Promise<void>((r) => requestAnimationFrame(() => r()));
      if (unmounted) return;

      try {
        fit.fit();
      } catch {
        /* container not yet sized */
      }

      const cols = term.cols || 80;
      const rows = term.rows || 30;
      const nextPtyId = createPtyId();

      // Resolve the profile. Warn user when their tab's profile id is
      // unrecognized (e.g. config drift) instead of silently falling back.
      const profile = findProfile(profileId);
      if (profileId !== DEFAULT_PROFILE_ID && !profile) {
        safeWrite(
          `\r\n\x1b[33m[toorin] unknown profile "${profileId}", falling back to config shell\x1b[0m\r\n`
        );
      }

      try {
        unlistenData = await listen<string>(`pty:${nextPtyId}:data`, (e) => {
          enqueueWrite(e.payload);
        });
        if (unmounted) {
          clearListeners();
          return;
        }

        unlistenExit = await listen<{ code: number | null; success: boolean }>(
          `pty:${nextPtyId}:exit`,
          (e) => {
            const code = e.payload?.code;
            const suffix = typeof code === 'number' ? ` (${code})` : '';
            exited = true;
            clearDataResize();
            unlistenData?.();
            unlistenData = null;
            ptyId = null;
            tabs.clearPtyId(leafId);
            safeWrite(`\r\n\x1b[2m[process exited${suffix}]\x1b[0m\r\n`);
          }
        );
        if (unmounted) {
          clearListeners();
          return;
        }

        unlistenWarning = await listen<string>(`pty:${nextPtyId}:warning`, (e) => {
          safeWrite(`\r\n\x1b[33m[toorin] ${e.payload}\x1b[0m\r\n`);
        });
        if (unmounted) {
          clearListeners();
          return;
        }

        ptyId = await api.ptySpawn({
          id: nextPtyId,
          cols,
          rows,
          shell: profile?.shell,
          shellArgs: profile?.shellArgs,
          cwd: profile?.cwd,
          env: profile?.env
        });
      } catch (err) {
        console.error('[toorin] pty_spawn failed:', err);
        clearListeners();
        safeWrite(`\r\n\x1b[31m[failed to spawn ${profile?.shell ?? cfg.shell}] ${err}\x1b[0m\r\n`);
        return;
      }

      if (unmounted) {
        if (ptyId) await api.ptyKill(ptyId).catch(() => {});
        clearListeners();
        return;
      }

      tabs.setPtyId(leafId, ptyId);

      // Paste chunking: a 300KB clipboard payload arrives as one bracketed-
      // paste sequence and would hit MAX_WRITE_BYTES on the Rust side.
      // Split into &lt; MAX chunks (headroom for the worst-case 4-byte chars)
      // so big pastes Just Work instead of getting rejected wholesale.
      const PASTE_CHUNK = 192 * 1024;
      disposeData = term.onData((data) => {
        if (!ptyId || exited) return;
        const id = ptyId;
        if (data.length <= PASTE_CHUNK) {
          api.ptyWrite(id, data).catch((err: unknown) => {
            console.error('[toorin] pty_write failed:', err);
            safeWrite(`\r\n\x1b[33m[toorin] write failed: ${err}\x1b[0m\r\n`);
          });
          return;
        }
        (async () => {
          let aborted = false;
          for (let i = 0; i < data.length; i += PASTE_CHUNK) {
            // Re-check at the head of every iteration — pty could have been
            // killed between chunks via tab close / changeProfile / process
            // exit. Without this the remaining chunks all round-trip to
            // Rust just to get "session not found" back; not data loss,
            // but a measurable latency hit on multi-MB pastes.
            if (exited || ptyId !== id) {
              aborted = true;
              break;
            }
            try {
              await api.ptyWrite(id, data.slice(i, i + PASTE_CHUNK));
            } catch (err) {
              console.error('[toorin] pty_write chunk failed:', err);
              safeWrite(
                `\r\n\x1b[33m[toorin] paste interrupted at ${Math.round((i / data.length) * 100)}%: ${err}\x1b[0m\r\n`
              );
              aborted = true;
              break;
            }
          }
          // No success-toast: a clean multi-MB paste is the normal case
          // and the user can see it in the terminal. Only surface the
          // failure path.
          void aborted;
        })();
      });
      // Debounced pty_resize — drag-resize fires ~60 onResize/sec; each
      // `master.resize()` is a syscall and lower shells (cmd/wsl) repaint
      // visibly on every one. Trailing-edge 50ms collapses the burst to
      // one final resize per gesture.
      let resizeTimer: ReturnType<typeof setTimeout> | null = null;
      let pendingResize: { cols: number; rows: number } | null = null;
      disposeResize = term.onResize(({ cols, rows }) => {
        if (!ptyId || exited) return;
        pendingResize = { cols, rows };
        if (resizeTimer) clearTimeout(resizeTimer);
        resizeTimer = setTimeout(() => {
          resizeTimer = null;
          const id = ptyId;
          const r = pendingResize;
          pendingResize = null;
          if (id && r) api.ptyResize(id, r.cols, r.rows).catch(console.error);
        }, 50);
      });

      resizeObserver = new ResizeObserver(() => scheduleFit());
      resizeObserver.observe(container);

      visibilityObserver = new IntersectionObserver((entries) => {
        for (const entry of entries) {
          if (entry.isIntersecting && entry.intersectionRatio > 0) {
            // Only focus when WE are the active leaf — otherwise a parallel
            // mount (changeProfile rotation, startup with N splits) hands
            // focus to whichever Terminal happens to intersect last,
            // non-deterministically.
            if (tabs.active?.activeLeafId === leafId) term.focus();
          }
        }
      });
      visibilityObserver.observe(container);

      try {
        const fn = await appWindow.onScaleChanged(() => scheduleFit());
        // Race guard — component might have unmounted between the await
        // start and resolve. Same pattern as Titlebar's unlistenResize.
        if (unmounted) fn();
        else unlistenScaleFactor = fn;
      } catch (err) {
        console.warn('[toorin] onScaleChanged listen failed:', err);
      }

      term.focus();
    })();

    return () => {
      unmounted = true;
      // Neutralise any racing `term.onData` / `term.onResize` callbacks
      // that were enqueued before we ran clearDataResize() — they all
      // check this flag before invoking the (about-to-die) PTY commands.
      exited = true;
      unloadWebgl();
      clearListeners();
      clearDataResize();
      unlistenScaleFactor?.();
      resizeObserver?.disconnect();
      visibilityObserver?.disconnect();
      search.unregisterAddon(leafId);
      if (ptyId) api.ptyKill(ptyId).catch(() => {});
      tabs.clearPtyId(leafId);
      term?.dispose();
    };
  });

  $effect(() => {
    const _ = theme.current;
    if (!term) return;
    const t = getTheme(theme.current);
    term.options.theme = themeFromConfig();
    term.options.fontWeight = t.mode === 'light' ? 500 : 400;
    term.options.fontWeightBold = t.mode === 'light' ? 700 : 700;
    term.options.minimumContrastRatio = 1;
    term.options.drawBoldTextInBrightColors = t.mode !== 'light';
    // Swap renderer on theme change. WebGL is faster but has no subpixel
    // AA — on light bg it produces sharp/aliased glyphs. Canvas (xterm
    // default after `webgl.dispose()`) uses the browser's 2D canvas AA
    // which is subpixel and looks correct on dark text/light bg.
    if (t.mode === 'light') unloadWebgl();
    else loadWebgl();
  });

  const liveFontSize = $derived(config.current['font-size']);
  const liveLineHeight = $derived(config.current['line-height']);
  const liveCursorBlink = $derived(config.current['cursor-blink']);
  const liveCursorStyle = $derived(config.current['cursor-style']);
  const liveScrollback = $derived(config.current.scrollback);
  $effect(() => {
    if (!term) return;
    const fs = liveFontSize;
    const lh = liveLineHeight;
    const cb = liveCursorBlink;
    const cs = liveCursorStyle;
    const sb = liveScrollback;
    try {
      term.options.fontSize = fs;
      term.options.lineHeight = lh;
      term.options.cursorBlink = cb;
      term.options.cursorStyle = cs;
      term.options.scrollback = sb;
      // Theme is applied by the dedicated theme.current $effect above —
      // don't re-apply here, avoids double-write on a single toggle.
      scheduleFit();
    } catch (e) {
      // User just changed font-size / cursor-style in config.toml and
      // pressed Ctrl+Shift+R; without xterm-surfacing they'd assume
      // the change took effect and wonder why nothing visibly changed.
      console.warn('[toorin] live config apply failed:', e);
      safeWrite(`\r\n\x1b[33m[toorin] live config apply failed: ${e}\x1b[0m\r\n`);
    }
  });

  // Explicit focus when the user switches tabs — IntersectionObserver doesn't
  // fire for `visibility` changes, so without this Alt+1 typing goes nowhere
  // until the user clicks. Read activeLeafId FIRST so non-active leaves
  // bail before subscribing to `focusTick` — keeps the dep graph narrow
  // and prevents N tabs × M panes worth of $effect refires on every
  // Alt+N keystroke.
  $effect(() => {
    if (!term) return;
    if (tabs.active?.activeLeafId !== leafId) return;
    const tick = tabs.focusTick;
    if (tick === 0) return;
    requestAnimationFrame(() => {
      // Component could have unmounted between $effect scheduling and the
      // RAF callback (fast tab close, HMR remount). Bail explicitly instead
      // of catching the exception inside xterm — saves a stack trace and
      // documents the intent at the call site.
      if (unmounted || !term) return;
      try {
        term.focus();
      } catch {
        /* disposed mid-RAF */
      }
    });
  });
</script>

<div
  class="terminal"
  bind:this={container}
  onmousedown={() => tabs.focusLeaf(tabId, leafId)}
  style:--terminal-pad-x="{config.current['padding-x']}px"
  style:--terminal-pad-y="{config.current['padding-y']}px"
  role="presentation"
></div>

<style>
  .terminal {
    width: 100%;
    height: 100%;
    padding: var(--terminal-pad-y) var(--terminal-pad-x);
    background: var(--bg);
    overflow: hidden;
  }
  .terminal :global(.xterm) {
    height: 100%;
    padding: 0;
  }
  .terminal :global(.xterm-viewport) {
    background-color: transparent !important;
  }
  .terminal :global(.xterm .xterm-screen) {
    background: transparent;
  }
  .terminal :global(.xterm-viewport::-webkit-scrollbar) {
    width: 10px;
  }
  .terminal :global(.xterm-viewport::-webkit-scrollbar-thumb) {
    /* `--border` is too low-contrast on light bg (~2:1) — user can't see
     * that the scrollback is scrollable. `--border-strong` gives ~3.6:1
     * which sits at the WCAG AA non-text minimum. */
    background: var(--border-strong);
    border-radius: 99px;
  }
  .terminal :global(.xterm-viewport::-webkit-scrollbar-thumb:hover) {
    background: var(--muted);
  }
</style>
