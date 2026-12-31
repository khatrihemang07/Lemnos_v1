// Safari's own attribute, which Svelte's types know on inputs only.
import 'svelte/elements';

declare module 'svelte/elements' {
  interface HTMLTextareaAttributes {
    autocorrect?: 'on' | 'off' | null;
  }
}
