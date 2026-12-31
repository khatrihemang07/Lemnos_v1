import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { FakeClient } from '../fake/fake';
import { type Prefs, Shell } from '../lib/shell.svelte';
import { message, view } from '../lib/testing';
import { itemsFor, keepSelection, selectionHolder } from './context';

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
    select('a', 'a guide');
    run(shell, 'p', 'Ask about this');
    expect(shell.store.drafts.a).toBe(
      'Half a thought\nAbout "Sow the leeks": \nAbout "a guide": ',
    );
  });
});

const select = (at: string, words: string) => {
  const node = document.querySelector(at)!.firstChild!;
  const from = node.textContent!.indexOf(words);
  getSelection()!.setBaseAndExtent(node, from, node, from + words.length);
};
const labels = (shell: Shell, at: Element) =>
  itemsFor(shell, at)?.items.map((i) => (i === '-' ? i : i.label));

describe('a right click', () => {
  let stop = () => {};
  beforeEach(() => {
    stop = keepSelection(window);
  });
  afterEach(() => {
    stop();
    getSelection()!.removeAllRanges();
    document.body.innerHTML = '';
  });
  /** As macOS WebKit does it: the press, then the word under it is selected, then the menu. */
  function rightClick(shell: Shell, at: string, word: string, press: object = { button: 2 }) {
    const target = document.querySelector(at)!;
    let found: ReturnType<typeof labels>;
    const menu = () => {
      found = labels(shell, target);
    };
    target.addEventListener('contextmenu', menu);
    target.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, ...press }));
    select(at, word);
    target.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    target.removeEventListener('contextmenu', menu);
    return found;
  }
  const whole = ['Copy message', 'Reply to this'];

  it('gives the message its own menu, and unselects the word WebKit picked', () => {
    expect(rightClick(chat(), 'p', 'leeks')).toEqual(whole);
    expect(String(getSelection())).toBe('');
  });
  it('does the same for Ctrl-click, and for a file', () => {
    expect(rightClick(chat(), 'p', 'leeks', { button: 0, ctrlKey: true })).toEqual(whole);
    const shell = chat();
    document.body.innerHTML = '<button data-file="garden/beds.md">beds.md</button>';
    expect(rightClick(shell, 'button', 'beds')).toEqual(['Copy name', 'Copy path']);
  });
  it('holds what the user had selected, first, and then the message', () => {
    const shell = chat();
    select('p', 'Sow');
    expect(rightClick(shell, 'p', 'leeks')).toEqual(['Copy', 'Ask about this', '-', ...whole]);
    expect(String(getSelection())).toBe('Sow');
  });
  it('leaves a selection that lies elsewhere out of it', () => {
    const shell = chat();
    document.body.insertAdjacentHTML('beforeend', '<div data-code="ls"><pre>ls</pre></div>');
    select('p', 'Sow');
    expect(rightClick(shell, 'pre', 'ls')).toEqual(['Copy code']);
    expect(String(getSelection())).toBe('Sow');
  });
  it('leaves a text field to the system, word and all', () => {
    const shell = chat();
    document.body.insertAdjacentHTML('beforeend', '<div contenteditable="true">Sow</div>');
    expect(rightClick(shell, '[contenteditable]', 'Sow')).toBeUndefined();
    expect(String(getSelection())).toBe('Sow');
  });
  it('keeps a selection made by hand when no right press came before the menu', () => {
    const shell = chat();
    const p = document.querySelector('p')!;
    p.dispatchEvent(new MouseEvent('pointerdown', { bubbles: true, button: 2 }));
    p.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'ContextMenu' }));
    select('p', 'Sow');
    p.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true }));
    expect(String(getSelection())).toBe('Sow');
    // The keyboard's menu key has focus on the page: the menu is that of where the words are.
    expect(labels(shell, selectionHolder()!)).toEqual(['Copy', 'Ask about this', '-', ...whole]);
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
