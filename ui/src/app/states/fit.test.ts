// No dialog, sheet, list or menu is wider than the window. jsdom lays nothing out, so this holds
// each one's width rules to that; the sizes themselves are measured in a browser.
import { describe, expect, it } from 'vitest';

const sources = import.meta.glob('../**/*.svelte', {
  query: '?raw',
  import: 'default',
  eager: true,
});
const styles = import.meta.glob('../**/*.css', { query: '?raw', import: 'default', eager: true });
const all = Object.entries({ ...sources, ...styles }) as [string, string][];

/** Every rule of a box that floats over the page. */
const BOXES =
  /(?:^|\n)\s*(?:[^{}\n]*?)(?:dialog|\.sheet|\.pal|\.picker|\.mn|\.se-sheet|\.toast)\b[^{}\n]*\{([^}]*)\}/g;

describe('what floats over the page', () => {
  it('never has a fixed width without a limit to the window', () => {
    const wide: string[] = [];
    for (const [file, text] of all)
      for (const [rule, body] of text.matchAll(BOXES)) {
        const fixed = /(?<![-\w])(width|min-width):\s*(\d{3,})px/.exec(body!);
        if (!fixed) continue;
        // A minimum wider than a narrow phone cannot be limited; a width can.
        const limited = /max-width:\s*(100%|calc\(|min\()/.test(body!);
        if (fixed[1] === 'min-width' ? Number(fixed[2]) > 320 : !limited)
          wide.push(`${file}: ${rule.trim()}`);
      }
    expect(wide).toEqual([]);
  });
  it('gives the shared dialog the window’s width to lay out in, not its own', () => {
    const dialog = all.find(([file]) => file.endsWith('frame/Dialog.svelte'))![1];
    // A grid track takes the width of what is in it, and `max-width: 100%` is then of that.
    expect(dialog).not.toMatch(/display:\s*grid;\s*place-items/);
    expect(dialog).toMatch(/dialog \{[^}]*width: 100%;[^}]*max-width: 420px;/);
  });
});
