/** Rules of the style sheets that a phone showed are needed, which a page without layout cannot. */
/// <reference types="node" />
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const sheet = (name: string) =>
  readFileSync(`src/lib/design/${name}.css`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const lists = sheet('lists');
/** Every rule as its selector and body, those inside an at-rule included. */
const rules = (css: string) =>
  [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({ on: m[1]!.trim(), body: m[2]! }));

describe('what Android draws larger', () => {
  it('never hides what overflows a figure', () => {
    const figures = /\.tx-(figure|dfig|amt)\b|\.tx-tile3 b|\.minis b\b|\.tx-cat \.ca\b|\.ma b/;
    for (const rule of rules(lists))
      if (figures.test(rule.on)) expect(rule.body, rule.on).not.toMatch(/overflow: hidden/);
  });

  it('lets Home’s small cards take a line of their own', () => {
    const row = rules(lists).find((r) => r.on === '.minis')!;
    expect(row.body).toContain('flex-wrap: wrap');
    const card = rules(lists).find((r) => r.on === '.minis button')!;
    expect(card.body).not.toMatch(/min-width: 0|container-type/);
  });

  it('styles the label of a small card, not the figure’s own span', () => {
    for (const css of [lists, sheet('platform')])
      expect(rules(css).some((r) => r.on === '.minis span')).toBe(false);
  });

  const shell = ['overlays', 'companion', 'platform', 'responsive'].map(sheet).join('');

  it('wraps a dialog’s header, so that Close is never pushed off', () => {
    const header = rules(sheet('overlays')).find((r) => r.on === '.mh')!;
    expect(header.body).toContain('flex-wrap: wrap');
  });

  it('puts an activity row’s date above its words', () => {
    const date = rules(shell).find((r) => r.on === ':root[data-large] .activity .meta')!;
    expect(date.body).toContain('order: -1');
  });

  // fit.ts measures against this box, so its width must not come from the figure.
});
