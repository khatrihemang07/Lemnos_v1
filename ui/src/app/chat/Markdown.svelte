<script lang="ts">
  import { parse } from '../lib/markdown';
  import { useShell } from '../lib/shell.svelte';
  import Inline from './Inline.svelte';

  let { text }: { text: string } = $props();
  const shell = useShell();
  const blocks = $derived(parse(text));
</script>

<div class="md">
  {#each blocks as b, i (i)}
    {#if b.type === 'code'}
      <div class="code" data-code={b.text}>
        <button class="btn copy" aria-label="Copy code" onclick={() => shell.copy(b.text)}>Copy</button>
        <pre><code>{b.text}</code></pre>
      </div>
    {:else if b.type === 'list'}
      <svelte:element this={b.ordered ? 'ol' : 'ul'}>
        {#each b.items as item, j (j)}<li><Inline parts={item} /></li>{/each}
      </svelte:element>
    {:else if b.type === 'heading'}
      <h3><Inline parts={b.inline} /></h3>
    {:else}
      <p><Inline parts={b.inline} /></p>
    {/if}
  {/each}
</div>

<style>
  .md > :global(* + *) { margin-top: 16px; }
  p { white-space: pre-line; }
  p, ul, ol { max-width: 70ch; }
  h3 { font-size: 16px; color: var(--l1); }
  ul { list-style: none; padding: 0; }
  ol { padding-left: 20px; }
  ul li { position: relative; padding-left: 16px; }
  ul li::before { content: ''; position: absolute; left: 2px; top: .72em; width: 5px; height: 5px; border-radius: 3px; background: var(--l4); }
  .md :global(strong) { font-weight: 600; color: var(--l1); }
  .md :global(a) { color: var(--lamp); }
  .md :global(.to) { color: var(--l3); overflow-wrap: anywhere; }
  /* A title shows on hover only; the keyboard is told in the line. */
  :global(.lm.mac) .md :global(a:focus-visible)::after { content: ' (' attr(title) ')'; color: var(--l3); overflow-wrap: anywhere; }
  .md :global(code) { font-size: .88em; }
  .code { position: relative; margin-inline: -12px; background: var(--plane); border-radius: var(--r1); }
  pre { padding: 16px 80px 16px 12px; overflow-x: auto; line-height: 1.6; }
  :global(.lm.mac) pre code { font-size: 14px; }
  .copy { position: absolute; right: 8px; top: 8px; }
  :global(.lm.mac) .copy { height: 32px; font-size: 13px; }
  :global(.lm.phone) .md > :global(* + *) { margin-top: 12px; }
  :global(.lm.phone) ul { padding-left: 4px; }
  :global(.lm.phone) li::before { background: var(--l3); }
  :global(.lm.phone) .md :global(code) { background: var(--plane); padding: 1px 5px; border-radius: 5px; font-size: 13px; }
  :global(.lm.phone) .code { margin-inline: 0; border-radius: var(--r2); display: flex; flex-direction: column; }
  :global(.lm.phone) .copy { position: static; margin-left: auto; background: none; box-shadow: none; color: var(--lamp); }
  :global(.lm.phone) pre { padding: 0 16px 16px; overscroll-behavior-x: contain; font-size: 13px; }
  :global(.lm.phone) .md pre :global(code) { background: none; padding: 0; }
</style>
