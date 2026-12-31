/** What the shell offers the app around it: Back, and the theme for the status bar. */
export type HostBridge = {
  handleBack(): boolean;
  theme: 'light' | 'dark';
};

declare global {
  interface Window {
    lemnos?: HostBridge;
    /** The Android app, seen from the page. */
    LemnosAndroid?: {
      haptic?(kind: Haptic): void;
      /**
       * Writes a file into Documents/Lemnos a piece at a time, or on Android 8 and 9 where the
       * system's save screen says. `saveStart` answers with a handle, `saveState` with `waiting`
       * while that screen is open, then `ready`, `cancelled` or `failed`; `saveEnd` with where the
       * file is, or nothing if it could not be written.
       */
      saveStart?(name: string, mime: string): string;
      saveState?(handle: string): string;
      saveChunk?(handle: string, base64: string): boolean;
      saveEnd?(handle: string): string;
      saveCancel?(handle: string): void;
    };
  }
}

/** A light tick as something passes a point, and a firmer one when something is done. */
export type Haptic = 'tick' | 'done';
/** Only the Android app can be felt; elsewhere this does nothing. */
export const haptic = (kind: Haptic) => window.LemnosAndroid?.haptic?.(kind);

export const THEME_EVENT = 'lemnos:theme';

export function announceTheme(theme: 'light' | 'dark') {
  if (window.lemnos) window.lemnos.theme = theme;
  window.dispatchEvent(new CustomEvent(THEME_EVENT, { detail: { theme } }));
}

type Back = { handleBack(): boolean; readonly canGoBack: boolean };

/**
 * Makes a browser's Back do what `handleBack` does, by keeping one history entry in front of the
 * page while there is something to close.
 */
export function backHistory(app: Back, win: Window = window) {
  let held = false;
  const hold = () => {
    if (held || !app.canGoBack) return;
    held = true;
    win.history.pushState({ lemnos: 'back' }, '');
  };
  const popped = () => {
    held = false;
    if (app.handleBack()) queueMicrotask(hold);
    else win.history.back();
  };
  win.addEventListener('popstate', popped);
  return { hold, stop: () => win.removeEventListener('popstate', popped) };
}

/** Where the phone's layout is used: a narrow window, or a phone on its side. */
export const SMALL = '(max-width: 699px), (pointer: coarse) and (max-height: 499px)';

/** Shorter than this by more, and it is a keyboard rather than a browser's bar coming and going. */
const KEYBOARD = 150;

/**
 * Keeps sheets and fields above an on-screen keyboard: publishes its height as `--keyboard`, and
 * marks the page with `data-keyboard` while it is up. Android shrinks the page itself, so there the
 * height is nothing and only the mark tells.
 */
export function trackKeyboard(win: Window = window): () => void {
  const view = win.visualViewport;
  if (!view) return () => {};
  const root = win.document.documentElement;
  /** The most seen at each width, which turning the device changes. */
  const tallest = new Map<number, number>();
  const update = () => {
    const covered = Math.max(0, win.innerHeight - view.height - view.offsetTop);
    root.style.setProperty('--keyboard', `${Math.round(covered)}px`);
    const most = Math.max(tallest.get(win.innerWidth) ?? 0, win.innerHeight);
    tallest.set(win.innerWidth, most);
    root.toggleAttribute('data-keyboard', most - view.height > KEYBOARD);
  };
  view.addEventListener('resize', update);
  view.addEventListener('scroll', update);
  update();
  return () => {
    view.removeEventListener('resize', update);
    view.removeEventListener('scroll', update);
    root.removeAttribute('data-keyboard');
  };
}
