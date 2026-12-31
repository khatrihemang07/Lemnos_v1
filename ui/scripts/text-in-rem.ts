// Text size is the root's font size (app/tokens.css), so every text has to be built in `rem`.
// The styles are written in pixels of the standard size, as the design is, and turned here.

const TEXT = /^(font|font-size|line-height)$/;

export const textInRem = {
  postcssPlugin: 'text-in-rem',
  Declaration(rule: { prop: string; value: string }) {
    if (!TEXT.test(rule.prop)) return;
    const value = rule.value.replace(/(\d*\.?\d+)px\b/g, (_, px) => `${Number(px) / 16}rem`);
    if (value !== rule.value) rule.value = value;
  },
};
