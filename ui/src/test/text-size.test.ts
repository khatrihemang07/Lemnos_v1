// @vitest-environment node
// Text size is the root's: every text on every screen is built in `rem`, so that it follows.
import { readdirSync, readFileSync } from 'node:fs';
import { preprocessCSS, resolveConfig } from 'vite';
import { describe, expect, it } from 'vitest';

const files = readdirSync('src', { recursive: true, encoding: 'utf8' })
  .filter((f) => /\.(svelte|css)$/.test(f) && !f.startsWith('app/fonts'))
  .map((f) => `src/${f}`);
const styles = (file: string) => {
  const text = readFileSync(file, 'utf8');
  return file.endsWith('.css')
    ? text
    : [...text.matchAll(/<style>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n');
};

describe('text size', () => {
  it('reaches every text, on every screen', async () => {
    const config = await resolveConfig({ configFile: 'vite.config.ts' }, 'build');
    const fixed: string[] = [];
    for (const file of files) {
      const { code } = await preprocessCSS(styles(file), `${file}.css`, config);
      for (const [rule] of code.matchAll(
        /(?<![-\w])(font|font-size|line-height):[^;}]*\dpx[^;}]*/g,
      ))
        fixed.push(`${file}: ${rule}`);
    }
    expect(fixed).toEqual([]);
  }, 60_000);
  it('is set on the root, which messages follow too', () => {
    const tokens = readFileSync('src/app/tokens.css', 'utf8');
    for (const [size, at] of [
      ['small', '87.5%'],
      ['large', '112.5%'],
      ['extra_large', '125%'],
    ])
      expect(tokens).toMatch(new RegExp(`data-text-size="${size}"\\]\\s*\\{\\s*font-size: ${at};`));
    expect(tokens).toMatch(/--read: 1rem;/);
  });
});
