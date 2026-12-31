import type { NoticeStatus } from '../../lib/client/transport';
import type { AiTarget, CoreSettings } from './engine';

export type SectionId =
  | 'general'
  | 'look'
  | 'ai'
  | 'devices'
  | 'notify'
  | 'data'
  | 'keys'
  | 'about';

export const SECTIONS: [SectionId, string][] = [
  ['general', 'General'],
  ['look', 'Appearance'],
  ['ai', 'AI'],
  ['devices', 'Devices'],
  ['notify', 'Notifications'],
  ['data', 'Data and privacy'],
  ['keys', 'Shortcuts'],
  ['about', 'About'],
];
export const GROUPS: SectionId[][] = [
  ['ai', 'devices'],
  ['general', 'look', 'notify'],
  ['data', 'about'],
];
export const titleOf = (id: SectionId) => SECTIONS.find(([s]) => s === id)?.[1] ?? '';

// [section, row, label, other words]
const INDEX: [SectionId, string, string, string][] = [
  ['general', 'openAtLogin', 'Open at login', 'start boot'],
  ['general', 'openFirst', 'Open first', 'home last chat start'],
  ['general', 'askBeforeStop', 'Ask before stopping a task', 'confirm cancel'],
  ['general', 'soundWhenDone', 'Sound when a task is done', 'audio noise'],
  ['look', 'theme', 'Theme', 'dark light colour night'],
  ['look', 'textSize', 'Text size', 'font bigger zoom'],
  ['look', 'reduceMotion', 'Reduce motion', 'animation'],
  ['look', 'nav', 'Modules: Dock or Rail', 'dock rail bar navigation'],
  ['ai', 'default', 'Default profile', 'default ai claude codex command model'],
  ['ai', 'ais', 'Profiles and models', 'limit test usage plan'],
  ['ai', 'add', 'Add a profile', 'key address api own server connection account'],
  ['ai', 'access', 'What the AI may do', 'permission full access folder'],
  ['devices', 'list', 'Paired devices', 'remove phone ipad pixel rename'],
  ['devices', 'pair', 'Pair a device', 'code phone add'],
  ['devices', 'browser', 'Browser access', 'ipad computer tailscale address'],
  ['notify', 'notices', 'Notifications on this device', 'alerts allow permission battery'],
  ['notify', 'notifyDone', 'When a task is done', 'notification'],
  ['notify', 'notifyNeeds', 'When a task needs you', 'notification'],
  ['notify', 'notifyFailed', 'When a task fails', 'notification error'],
  ['notify', 'quiet', 'Quiet hours', 'do not disturb night mute'],
  ['data', 'stored', 'What is stored', 'privacy where size'],
  ['data', 'macAccess', 'Mac access', 'full disk accessibility screen recording permission'],
  ['data', 'keepActivity', 'Keep step details for', 'history retention activity output diffs'],
  ['data', 'export', 'Export', 'download backup'],
  ['data', 'wipe', 'Delete all', 'erase clear remove'],
  ['keys', 'keys', 'Keyboard shortcuts', 'keys'],
  ['about', 'version', 'Version', 'about'],
  ['about', 'licences', 'Licences', 'license open source fonts'],
];

/** The kind of device the interface runs on: notices are for the two apps. */
export type Kind = 'mac' | 'android' | 'browser';

/** Whether a device of this kind has the row. */
function has(kind: Kind, section: SectionId, row: string): boolean {
  if (row === 'soundWhenDone' || row === 'macAccess') return kind === 'mac';
  // Opening at login is the Mac's own matter.
  if (row === 'openAtLogin') return kind !== 'browser';
  return section !== 'notify' || kind !== 'browser';
}

export function findSettings(q: string, phone: boolean, kind: Kind = phone ? 'android' : 'mac') {
  const w = q.trim().toLowerCase();
  if (!w) return [];
  return INDEX.filter(
    ([section, row, name, more]) =>
      has(kind, section, row) &&
      !(phone && (section === 'keys' || row === 'nav')) &&
      `${name} ${more} ${titleOf(section)}`.toLowerCase().includes(w),
  )
    .slice(0, 7)
    .map(([section, row, name]) => ({ section, row, name }));
}

export type ProfileForm = {
  harness: 'claude' | 'codex' | 'command_code' | 'address';
  name: string;
  account: 'own' | 'token' | 'folder';
  path: string;
  url: string;
  key: string;
};
export type ProfileErrors = Partial<Record<'name' | 'path' | 'url' | 'key', string>>;

export const nameProblem = (name: string, taken: string[]) => {
  const n = name.trim().toLowerCase();
  if (!n) return 'Give it a name.';
  return taken.some((t) => t.toLowerCase() === n) ? 'That name is already used.' : '';
};

export function profileProblems(f: ProfileForm, taken: string[]): ProfileErrors {
  const errors: ProfileErrors = {};
  const name = nameProblem(f.name, taken);
  if (name) errors.name = name;
  if (f.harness === 'address') {
    if (!/^https?:\/\/[^\s/]+/i.test(f.url.trim())) errors.url = 'Start with https:// or http://';
  } else if (f.harness === 'claude' && f.account !== 'own' && !f.path.trim()) {
    errors.path = `Say where the ${f.account === 'token' ? 'file' : 'folder'} is.`;
  }
  return errors;
}

export function accountLine(t: AiTarget, account?: string | null): string {
  if (t.kind === 'endpoint') return `${t.address}, answers only`;
  if (t.token_file) return `Token file ${t.token_file}`;
  if (t.config_folder) return `Config folder ${t.config_folder}`;
  return account || "This Mac's sign-in";
}

export const countdown = (left: number) =>
  left > 0
    ? `Works for ${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`
    : 'This code has ended. Get a new one.';

export const size = (bytes: number) =>
  bytes <= 0
    ? 'Nothing'
    : bytes < 1_000_000
      ? 'Under 1 MB'
      : bytes < 1_000_000_000
        ? `${Math.round(bytes / 1_000_000)} MB`
        : `${(bytes / 1_000_000_000).toFixed(1)} GB`;

export const summaryOf = {
  notify(
    s: Pick<CoreSettings, 'notifyDone' | 'notifyNeeds' | 'notifyFailed' | 'quietHours'>,
  ): string {
    const n = [s.notifyDone, s.notifyNeeds, s.notifyFailed].filter(Boolean).length;
    if (!n) return 'All off';
    return `${n === 3 ? 'All on' : `${n} of 3 on`}${s.quietHours ? ', quiet at night' : ''}`;
  },
};

/** What the Settings list says of notices: this device's state, then what is told. */
export function noticeSummary(
  kind: Kind,
  status: NoticeStatus | null,
  s: Parameters<typeof summaryOf.notify>[0],
): string {
  if (kind === 'browser') return 'Mac and phone apps';
  if (!status) return '';
  if (!status.on) return `Off on this ${kind === 'mac' ? 'Mac' : 'phone'}`;
  if (status.permission === 'unavailable') return 'Not available here';
  if (status.permission === 'denied' || status.restricted) return 'Held back by the system';
  if (status.permission === 'prompt') return 'Not allowed yet';
  return summaryOf.notify(s);
}
