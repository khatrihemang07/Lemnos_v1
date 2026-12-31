/** A text box as tall as its words, up to what its style allows. */
export function grow(box: HTMLTextAreaElement, rest = 'auto'): void {
  box.style.height = rest;
  if (box.value && box.scrollHeight) box.style.height = `${box.scrollHeight}px`;
}
