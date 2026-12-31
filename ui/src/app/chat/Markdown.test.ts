import { render } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';
import Markdown from './Markdown.svelte';

const link = (text: string) => {
  const { container } = render(Markdown, { text });
  return { a: container.querySelector('a')!, said: container.textContent!.trim() };
};

describe('a link in an answer', () => {
  it('says where it goes', () => {
    const { a, said } = link('[the guide](https://example.org/p)');
    expect(a.title).toBe('https://example.org/p');
    expect(said).toBe('the guide');
  });
  it('shows the real address beside words that look like another', () => {
    for (const words of ['bank.example', 'https://bank.example/in', 'go to www.bank.example now'])
      expect(link(`[${words}](https://other.example/x)`).said).toBe(
        `${words} (https://other.example/x)`,
      );
    expect(link('[bank.example](https://bank.example@other.example)').said).toContain(
      '@other.example',
    );
  });
  it('says an address only once when the words are that address', () => {
    for (const words of ['https://example.org', 'example.org', 'https://example.org/'])
      expect(link(`[${words}](https://example.org)`).said).toBe(words);
  });
});
