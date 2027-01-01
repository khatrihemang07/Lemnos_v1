// Reduced motion stops what CSS moves (tokens.css). Nothing may move by another way.
import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const sources = (readdirSync('src', { recursive: true }) as string[]).filter(
  (f) => /\.(svelte|ts|css)$/.test(f) && !f.endsWith('.test.ts'),
);

describe('reduced motion', () => {
  it('stops every animation and transition, by the setting and by the system’s', () => {
    const css = readFileSync('src/app/tokens.css', 'utf8');
    for (const where of [
      /@media \(prefers-reduced-motion: reduce\) \{\s*\*,\s*\*::before,\s*\*::after \{([^}]*)\}/,
      /:root\[data-motion="reduce"\] \*,[^{]*\{([^}]*)\}/,
    ]) {
      const rule = css.match(where)![1];
      expect(rule).toContain('animation: none !important');
      expect(rule).toContain('transition-duration: 1ms !important');
    }
  });
  it('is not passed by: nothing is moved from script or scrolls smoothly', () => {
    const moved =
      /behavior: *['"]smooth|(?<!over)scroll-behavior|\.animate\(|(transition|in|out|animate):(fly|fade|slide|scale|flip)|requestAnimationFrame|<animate/;
    expect(sources.filter((f) => moved.test(readFileSync(`src/${f}`, 'utf8')))).toEqual([]);
  });
});

describe('a page at rest', () => {
  it('has no animation that never ends, which would keep a phone redrawing', () => {
    const endless = /(animation(-iteration-count)?|animationIterationCount) *:[^;}]*\binfinite\b/;
    expect(sources.filter((f) => endless.test(readFileSync(`src/${f}`, 'utf8')))).toEqual([]);
  });
});
