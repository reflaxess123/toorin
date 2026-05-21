import { invoke } from '@tauri-apps/api/core';
import type { Config } from './config';

export type PtySpawnArgs = {
  id?: string;
  cols: number;
  rows: number;
  shell?: string;
  shellArgs?: string[];
  cwd?: string;
  env?: Record<string, string>;
};

export type ExitPayload = {
  code: number | null;
  success: boolean;
  error: string | null;
};

export type ShellAvailability = {
  name: string;
  available: boolean;
  resolvedPath: string | null;
};

export const api = {
  // PTY
  ptySpawn: (args: PtySpawnArgs) =>
    invoke<string>('pty_spawn', {
      args: {
        id: args.id,
        cols: args.cols,
        rows: args.rows,
        shell: args.shell,
        shell_args: args.shellArgs,
        cwd: args.cwd,
        env: args.env
      }
    }),
  ptyWrite: (id: string, data: string) => invoke<void>('pty_write', { id, data }),
  ptyResize: (id: string, cols: number, rows: number) =>
    invoke<void>('pty_resize', { id, cols, rows }),
  ptyKill: (id: string) => invoke<void>('pty_kill', { id }),
  listAvailableShells: (requested: string[]) =>
    invoke<ShellAvailability[]>('list_available_shells', { requested }),

  // Config
  getConfig: () => invoke<Config>('get_config'),
  reloadConfig: () => invoke<Config>('reload_config'),
  configFilePath: () => invoke<string>('config_file_path'),
  configLastError: () => invoke<string | null>('config_last_error'),

  // External
  openUrl: (url: string) => invoke<void>('open_url', { url }),
  openConfigFile: () => invoke<void>('open_config_file')
};
