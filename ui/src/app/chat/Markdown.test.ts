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

describe('an answer on the page', () => {
  const show = (text: string) => render(Markdown, { text }).container;
  it('draws a table with its own Copy', () => {
    const c = show('| App | Memory |\n|---|---|\n| **Mail** | 98 MB |\n| Notes | |');
    expect([...c.querySelectorAll('th')].map((e) => e.textContent)).toEqual(['App', 'Memory']);
    expect(c.querySelectorAll('tbody tr')).toHaveLength(2);
    expect(c.querySelector('td strong')!.textContent).toBe('Mail');
    expect((c.querySelectorAll('td')[1] as HTMLElement).style.textAlign).toBe('right');
    expect(c.querySelector('button')!.getAttribute('aria-label')).toBe('Copy table');
  });
  it('draws nested lists, task boxes and quotes, and names a fence', () => {
    const c = show('3. a\n   - [x] b\n\n> q\n\n```sh\nls\n```');
    expect(c.querySelector('ol')!.getAttribute('start')).toBe('3');
    expect(c.querySelector('ol ul [aria-label="Done"]')).toBeTruthy();
    expect(c.querySelector('blockquote')!.textContent).toBe('q');
    expect(c.querySelector('.lang')!.textContent).toBe('sh');
  });
  it('shows HTML as words, and a bare address once', () => {
    const c = show('<script>x</script> <b>y</b> https://example.org/é');
    expect(c.querySelector('script, b')).toBeNull();
    expect(c.textContent!.trim()).toBe('<script>x</script> <b>y</b> https://example.org/é');
  });
});
