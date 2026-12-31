import { describe, expect, it } from 'vitest';
import { parse } from './markdown';

describe('parse', () => {
  it('reads paragraphs, lists, headings and code', () => {
    const blocks = parse(
      '# Title\n\nSome **bold** and `code`.\n\n- a\n- b\n\n1. x\n2. y\n\n```ts\nconst a = 1;\n```',
    );
    expect(blocks.map((b) => b.type)).toEqual(['heading', 'paragraph', 'list', 'list', 'code']);
    expect(blocks[1]).toMatchObject({
      inline: [
        { type: 'text', text: 'Some ' },
        { type: 'strong', text: 'bold' },
        { type: 'text', text: ' and ' },
        { type: 'code', text: 'code' },
        { type: 'text', text: '.' },
      ],
    });
    expect(blocks[3]).toMatchObject({ ordered: true });
    expect(blocks[4]).toEqual({ type: 'code', text: 'const a = 1;' });
  });
  it('keeps an unfinished code block while an answer is written', () => {
    expect(parse('```\nhalf')).toEqual([{ type: 'code', text: 'half' }]);
  });
  it('keeps markup as text and links only to the web', () => {
    expect(parse('<img src=x onerror=alert(1)>')[0]).toMatchObject({
      inline: [{ type: 'text', text: '<img src=x onerror=alert(1)>' }],
    });
    expect(parse('[a](https://example.org/p) [b](javascript:alert(1))')[0]).toMatchObject({
      inline: [
        { type: 'link', text: 'a', href: 'https://example.org/p' },
        { type: 'text', text: ' [b](javascript:alert(1))' },
      ],
    });
  });
  it('keeps a text that follows a list line', () => {
    expect(parse('Notes:\n- a').map((b) => b.type)).toEqual(['paragraph', 'list']);
  });
});
