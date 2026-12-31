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
