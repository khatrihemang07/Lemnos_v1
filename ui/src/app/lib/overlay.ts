// A full page, sheet or question covers the rest: what is under it can be neither pressed,
// tabbed to nor read out.

const held = new WeakMap<Element, number>();

export function overlay(node: HTMLElement) {
  const covered: HTMLElement[] = [];
  let at: HTMLElement = node;
  while (at.parentElement && !at.classList.contains('lm')) {
    for (const other of at.parentElement.children) {
      // What is only said, such as a toast, is still to be heard.
      if (other === at || other.getAttribute('role') === 'status') continue;
      if (!(other instanceof HTMLElement) || other.matches('style, script')) continue;
      covered.push(other);
    }
    at = at.parentElement;
  }
  for (const el of covered) {
    held.set(el, (held.get(el) ?? 0) + 1);
    el.inert = true;
  }
  return {
    destroy() {
      for (const el of covered) {
        const left = (held.get(el) ?? 1) - 1;
        held.set(el, left);
        if (!left) el.inert = false;
      }
    },
  };
}
