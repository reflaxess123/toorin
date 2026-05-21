import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { FALLBACK_CONFIG, type Config } from '$lib/config';
import { api } from '$lib/tauri';

class ConfigStore {
  current = $state<Config>(FALLBACK_CONFIG);
  loaded = $state(false);
  path = $state<string | null>(null);
  error = $state<string | null>(null);
  bridgeUnreachable = $state<boolean>(false);

  private unlistenUpdated: UnlistenFn | null = null;
  private unlistenError: UnlistenFn | null = null;
  /** Sentinel set before `listen` resolves so a concurrent second `load()`
   *  doesn't stack listeners. */
  private listenersInFlight = false;

  async load() {
    if (!this.unlistenUpdated && !this.listenersInFlight) {
      this.listenersInFlight = true;
      try {
        this.unlistenUpdated = await listen<Config>('config-updated', (e) => {
          this.current = e.payload;
        });
        // `config-error` event now always carries `string | null` — null
        // clears the toast, string sets it.
        this.unlistenError = await listen<string | null>('config-error', (e) => {
          this.error = e.payload ?? null;
        });
      } catch (e) {
        console.error('[toorin] config event listen failed:', e);
      } finally {
        this.listenersInFlight = false;
      }
    }

    try {
      this.current = await api.getConfig();
      this.path = await api.configFilePath();
      this.error = await api.configLastError();
      this.bridgeUnreachable = false;
    } catch (e) {
      console.error('[toorin] failed to load config, using fallback:', e);
      this.bridgeUnreachable = true;
    } finally {
      this.loaded = true;
    }
    return this.current;
  }

  async reload() {
    try {
      this.current = await api.reloadConfig();
      this.error = await api.configLastError();
      // A successful reload means the bridge is alive again.
      this.bridgeUnreachable = false;
    } catch (e) {
      console.error('[toorin] reload_config failed:', e);
      this.bridgeUnreachable = true;
    }
    return this.current;
  }

  dismissError() {
    this.error = null;
  }
}

export const config = new ConfigStore();
