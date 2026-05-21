export type ShellDef = {
  /** stable id used in palette / future profiles */
  id: string;
  /** display label for settings dropdown / palette */
  label: string;
  /** executable name (resolved against PATH on Rust side) or absolute path */
  command: string;
  /** default args passed before the user-injected UTF-8 setup */
  defaultArgs: string[];
};

/**
 * Catalog of well-known shells. Adding a new shell is one entry here — the
 * settings dropdown, the future "new tab in <shell>" palette command, and
 * profile editor all derive from this list.
 */
export const SHELLS: ShellDef[] = [
  {
    id: 'powershell',
    label: 'Windows PowerShell 5.1',
    command: 'powershell.exe',
    defaultArgs: ['-NoLogo']
  },
  {
    id: 'pwsh',
    label: 'PowerShell 7+',
    command: 'pwsh.exe',
    defaultArgs: ['-NoLogo']
  },
  {
    id: 'cmd',
    label: 'Command Prompt',
    command: 'cmd.exe',
    defaultArgs: []
  },
  {
    id: 'wsl',
    label: 'WSL (default distro)',
    command: 'wsl.exe',
    defaultArgs: []
  },
  {
    id: 'gitbash',
    label: 'Git Bash',
    command: 'C:\\Program Files\\Git\\bin\\bash.exe',
    defaultArgs: ['--login', '-i']
  }
];

export function findShell(command: string): ShellDef | undefined {
  const lc = command.toLowerCase();
  return SHELLS.find((s) => s.command.toLowerCase() === lc);
}

export const shellOptions = SHELLS.map((s) => ({
  value: s.command,
  label: s.label
}));
