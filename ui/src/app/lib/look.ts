// How the app looks: theme, text size and motion, painted again at the next start before the
// engine has answered.
import type { CoreSettings, TextSize } from '../settings/engine';
import { announceTheme } from './host';

const THEME = 'lemnos.theme';
const SIZE = 'lemnos.textSize';
const MOTION = 'lemnos.reduceMotion';

const dark = () => window.matchMedia?.('(prefers-color-scheme: dark)').matches ?? true;
const size = (s: unknown): TextSize =>
  s === 'small' || s === 'large' || s === 'extra_large' ? s : 'standard';

function paint(theme: 'light' | 'dark', text: TextSize, still: boolean) {
  const root = document.documentElement;
  root.dataset.theme = theme;
  root.dataset.textSize = text;
  if (still) root.dataset.motion = 'reduce';
  else delete root.dataset.motion;
}

export function applyLook(s: Pick<CoreSettings, 'theme' | 'textSize' | 'reduceMotion'>) {
  const theme = s.theme === 'system' ? (dark() ? 'dark' : 'light') : s.theme;
  paint(theme, size(s.textSize), !!s.reduceMotion);
  announceTheme(theme);
  try {
    localStorage.setItem(THEME, theme);
    localStorage.setItem(SIZE, size(s.textSize));
    localStorage.setItem(MOTION, s.reduceMotion ? '1' : '');
  } catch {
    // Without storage the first paint follows the device.
  }
}

export function paintRemembered() {
  let theme: string | null = null;
  let text: string | null = null;
  let still = false;
  try {
    theme = localStorage.getItem(THEME);
    text = localStorage.getItem(SIZE);
    still = localStorage.getItem(MOTION) === '1';
  } catch {
    // As above.
  }
  paint(theme === 'light' || (theme !== 'dark' && !dark()) ? 'light' : 'dark', size(text), still);
}
