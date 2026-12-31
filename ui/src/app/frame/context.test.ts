import { describe, expect, it, vi } from 'vitest';
import { FakeClient } from '../fake/fake';
import { type Prefs, Shell } from '../lib/shell.svelte';
import { message, view } from '../lib/testing';
import { itemsFor } from './context';

const prefs = { settings: {}, set: async () => {} } as unknown as Prefs;

function chat(phone = false) {
  localStorage.clear();
  const shell = new Shell(new FakeClient('home', 'browser'), phone, prefs);
  shell.place = 'chat';
  shell.openId = 'a';
  shell.store.views.a = view({ messages: [message({ text: 'Sow the leeks' })] });
  document.body.innerHTML =
    '<div data-turn="m1" class="md"><p>Sow the leeks <a href="https://example.org/leeks">a guide</a></p></div>';
  return shell;
}
const run = (shell: Shell, at: string, label: string) => {
  const item = itemsFor(shell, document.querySelector(at)!)!.items.find(
    (i) => i !== '-' && i.label === label,
  );
  if (item && item !== '-') item.run!();
};

describe('asking about something', () => {
  it('adds to the draft rather than replacing it', () => {
    const shell = chat();
    shell.store.draft('a', 'Half a thought');
    run(shell, 'p', 'Reply to this');
    expect(shell.store.drafts.a).toBe('Half a thought\nAbout "Sow the leeks": ');
    // jsdom has no selection to speak of.
    vi.stubGlobal('getSelection', () => ({ toString: () => 'leeks', containsNode: () => true }));
    run(shell, 'p', 'Ask about this');
    expect(shell.store.drafts.a).toMatch(/^Half a thought\nAbout "Sow the leeks": \nAbout "/);
    vi.unstubAllGlobals();
  });
});

describe('a long press on a link', () => {
  it('shows the address on a phone', () => {
    const found = itemsFor(chat(true), document.querySelector('a')!)!;
    expect(found.items.map((i) => i !== '-' && i.label)).toEqual([
      'https://example.org/leeks',
      'Copy address',
    ]);
  });
});
