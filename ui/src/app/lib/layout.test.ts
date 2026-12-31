import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { DETAIL_MIN, detailWidth, LIST_MIN, railFits, TEXT, tight } from './layout';

describe('two columns on the Mac', () => {
  const sizes = [720, 800, 900, 1000, 1280, 1920];
  it('leaves the detail what it needs beside the list, with the dock or with the rail', () => {
    for (const width of sizes)
      for (const text of ['small', 'standard', 'large'] as const) {
        const rail = railFits(width, text);
        // The smallest window holds both with the dock, so neither is ever shown alone.
        expect(detailWidth(width, rail)).toBeGreaterThanOrEqual(
          rail ? DETAIL_MIN * TEXT[text] : 400,
        );
      }
  });
  it('gives way from the rail to the dock in a small window', () => {
    expect(railFits(720, 'standard')).toBe(false);
    expect(railFits(800, 'small')).toBe(false);
    expect(railFits(900, 'large')).toBe(false);
    expect(railFits(900, 'standard')).toBe(true);
    expect(railFits(1000, 'large')).toBe(true);
  });
  it('moves the tools under a heading where one line cannot hold both', () => {
    expect(tight(720, false)).toBe(true);
    expect(tight(1000, false)).toBe(true);
    expect(tight(1280, false)).toBe(false);
  });
  it('never lets the list go under its least width', () => {
    const css = readFileSync('src/app/tokens.css', 'utf8');
    const lists = css.match(/--list: .*;/g)!;
    expect(lists).toHaveLength(2);
    for (const rule of lists) expect(rule).toContain(`max(${LIST_MIN}px,`);
  });
});
