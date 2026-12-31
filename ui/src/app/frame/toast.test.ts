import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const read = (path: string) => readFileSync(`src/app/${path}`, 'utf8');

describe('a toast covers nothing', () => {
  it('sits in the dock’s own row on the Mac, or under the rail’s places', () => {
    const css = read('frame/Toast.svelte');
    expect(css).toMatch(/\.lm\.mac\) \.toast \{[^}]*bottom:/);
    expect(css).not.toMatch(/\.lm\.mac\) \.toast \{[^}]*top:/);
    expect(css).toContain('calc(50vw - 200px)');
  });
  it('has room made for it under every phone layer that reaches the bottom', () => {
    for (const file of [
      'App.svelte',
      'home/PhoneScreen.svelte',
      'chat/PhoneChat.svelte',
      'chat/Compose.svelte',
      'frame/Sheet.svelte',
      'activity/Sheet.svelte',
    ])
      expect(read(file), file).toContain('var(--toast, 0px)');
  });
});

describe('the Mac’s title bar strip', () => {
  it('is covered by the background, so nothing scrolls under the window’s buttons', () => {
    const rule = read('App.svelte').match(/\.drag \{[^}]*\}/)![0];
    expect(rule).toContain('background: var(--ground)');
    // The buttons are centred 26px down and end at 33.
    expect(Number(rule.match(/height: (\d+)px/)![1])).toBeGreaterThanOrEqual(34);
    expect(read('App.svelte')).toMatch(/\.rail \.drag \{[^}]*var\(--plane\)/);
  });
});

describe('the right edge on the Mac', () => {
  it('takes Analysis’ toggles all the way to it, past their 2px of padding', () => {
    expect(read('analysis/analysis.css')).toMatch(
      /\.an-phone-no \.an-controls \{\s*margin-right: -2px;/,
    );
  });
});
