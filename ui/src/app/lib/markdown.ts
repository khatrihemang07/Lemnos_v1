// A small markdown reader that answers with a tree, never with HTML, so nothing in an answer
// can become markup.

export type Inline =
  | { type: 'text' | 'strong' | 'em' | 'code'; text: string }
  | { type: 'link'; text: string; href: string };
export type Block =
  | { type: 'paragraph' | 'heading'; inline: Inline[] }
  | { type: 'list'; ordered: boolean; items: Inline[][] }
  | { type: 'code'; text: string };

const TOKEN =
  /`([^`\n]+)`|\*\*([^\n]+?)\*\*|\[([^\]\n]+)\]\((https?:\/\/[^\s)]+|mailto:[^\s)]+)\)|(?<![\w*])\*([^\s*][^*\n]*?)\*(?![\w*])/g;

export function inline(text: string): Inline[] {
  const out: Inline[] = [];
  let at = 0;
  for (const m of text.matchAll(TOKEN)) {
    if (m.index > at) out.push({ type: 'text', text: text.slice(at, m.index) });
    if (m[1] !== undefined) out.push({ type: 'code', text: m[1] });
    else if (m[2] !== undefined) out.push({ type: 'strong', text: m[2] });
    else if (m[3] !== undefined) out.push({ type: 'link', text: m[3], href: m[4]! });
    else out.push({ type: 'em', text: m[5]! });
    at = m.index + m[0].length;
  }
  if (at < text.length) out.push({ type: 'text', text: text.slice(at) });
  return out;
}

const ADDRESS =
  /(?:https?:\/\/|mailto:|www\.)\S+|[\p{L}\p{N}-]+(?:\.[\p{L}\p{N}-]+)*\.\p{L}{2,}|\d+(?:\.\d+){3}/iu;
const bare = (s: string) =>
  s
    .trim()
    .replace(/^(https?:\/\/|mailto:)/i, '')
    .replace(/\/$/, '')
    .toLowerCase();

/** Where a link really goes, and whether its words look like some other address. */
export function destination(text: string, href: string): { real: string; misleads: boolean } {
  let real = href;
  try {
    // Look-alike letters in a name are spelled out.
    real = new URL(href).href;
  } catch {
    // Shown as written.
  }
  return { real, misleads: ADDRESS.test(text) && bare(text) !== bare(real) };
}

const ITEM = /^\s*([-*]|\d+[.)])\s+(.*)$/;

export function parse(source: string): Block[] {
  const blocks: Block[] = [];
  const lines = source.replace(/\r\n?/g, '\n').split('\n');
  let para: string[] = [];
  const flush = () => {
    if (para.length) blocks.push({ type: 'paragraph', inline: inline(para.join('\n')) });
    para = [];
  };
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i]!;
    const item = ITEM.exec(line);
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    if (/^\s*```/.test(line)) {
      flush();
      const code: string[] = [];
      while (++i < lines.length && !/^\s*```\s*$/.test(lines[i]!)) code.push(lines[i]!);
      blocks.push({ type: 'code', text: code.join('\n') });
    } else if (item) {
      flush();
      const ordered = /\d/.test(item[1]!);
      const last = blocks.at(-1);
      if (last?.type === 'list' && last.ordered === ordered) last.items.push(inline(item[2]!));
      else blocks.push({ type: 'list', ordered, items: [inline(item[2]!)] });
    } else if (heading) {
      flush();
      blocks.push({ type: 'heading', inline: inline(heading[1]!) });
    } else if (!line.trim()) flush();
    else para.push(line);
  }
  flush();
  return blocks;
}
