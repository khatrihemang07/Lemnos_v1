// Wide and narrow windows are laid out by different components. What is typed or opened in one
// is handed to the other as the window is resized.
import { onDestroy } from 'svelte';

const held = new Map<string, () => unknown>();
let kept = new Map<string, unknown>();

/** Takes what the parts on screen hold. Called just before the layout is changed. */
export function carry(): void {
  kept = new Map([...held].map(([key, get]) => [key, get()]));
}

/** Nothing of before goes to what comes next. */
export function forget(): void {
  kept.clear();
}

/**
 * Called in a component's script: `get` says what it holds. Answers what was held under this
 * name before the layout changed, once.
 */
export function carried<T>(key: string, get: () => T): T | undefined {
  held.set(key, get);
  onDestroy(() => {
    if (held.get(key) === get) held.delete(key);
  });
  const was = kept.get(key) as T | undefined;
  kept.delete(key);
  return was;
}
