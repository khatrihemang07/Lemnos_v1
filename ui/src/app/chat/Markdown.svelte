<script lang="ts">
  import { type Block, parse, tsv } from '../lib/markdown';
  import { useShell } from '../lib/shell.svelte';
  import Inline from './Inline.svelte';

  let { text, writing = false }: { text: string; /** The answer is still being written. */ writing?: boolean } = $props();
  const shell = useShell();
  const blocks = $derived(parse(text, writing));
</script>

{#snippet show(list: Block[])}
  {#each list as b, i (i)}
    {#if b.type === 'code'}
      {@const lang = b.lang.slice(0, 16)}
      <div class="code" data-code={b.text} style:--lang="{lang.length}ch">
        <div class="tools">
          {#if lang}<span class="lang">{lang}</span>{/if}
          <button class="btn copy" aria-label="Copy code" onclick={() => shell.copy(b.text)}>Copy</button>
        </div>
        <pre><code>{b.text}</code></pre>
      </div>
    {:else if b.type === 'table'}
      <div class="table">
        <button class="btn copy" aria-label="Copy table" onclick={() => shell.copy(tsv(b))}>Copy</button>
        <div class="scroll">
          <table>
            <thead>
              <tr>{#each b.head as cell, c (c)}<th style:text-align={b.align[c]}><Inline parts={cell} /></th>{/each}</tr>
            </thead>
            <tbody>
              {#each b.rows as row, r (r)}
                <tr>
                  {#each row as cell, c (c)}
                    <td style:text-align={b.align[c]}><div class:long={cell.reduce((n, p) => n + ('text' in p ? p.text.length : 0), 0) > 32}><Inline parts={cell} /></div></td>
                  {/each}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </div>
    {:else if b.type === 'list'}
      <svelte:element this={b.ordered ? 'ol' : 'ul'} start={b.ordered && b.start !== 1 ? b.start : undefined}>
        {#each b.items as item, j (j)}
          <li class:task={item.task !== undefined}>
            {#if item.task !== undefined}<span class="tick" class:done={item.task} role="img" aria-label={item.task ? 'Done' : 'Not done'}></span>{/if}
            {@render show(item.blocks)}
          </li>
        {/each}
      </svelte:element>
    {:else if b.type === 'quote'}
      <blockquote>{@render show(b.blocks)}</blockquote>
    {:else if b.type === 'rule'}
      <hr />
    {:else if b.type === 'heading'}
      <svelte:element this={b.level === 1 ? 'h3' : b.level === 2 ? 'h4' : 'h5'}><Inline parts={b.inline} /></svelte:element>
    {:else}
      <p><Inline parts={b.inline} /></p>
    {/if}
  {/each}
{/snippet}

<div class="md">{@render show(blocks)}</div>

<style>
  .md > :global(* + *), blockquote > :global(* + *) { margin-top: 16px; }
  li > :global(* + *) { margin-top: 8px; }
  li > :global(.tick + *), li > :global(p + :is(ul, ol)) { margin-top: 0; }
  p { white-space: pre-line; }
  p, h3, h4, h5, hr { max-width: 80ch; }
  h3, h4, h5 { font-weight: 600; color: var(--l1); line-height: 1.4; }
  h3 { font-size: 20px; }
  h4 { font-size: 16px; }
  h5 { font-size: 14px; color: var(--l3); }
  .md > :global(* + h3), .md > :global(* + h4) { margin-top: 24px; }
  ul { list-style: none; padding: 0; }
  ol { padding-left: 24px; }
  ul > li, ol > li.task { position: relative; padding-left: 16px; }
  ul > li::before { content: ''; position: absolute; left: 2px; top: .72em; width: 5px; height: 5px; border-radius: 3px; background: var(--l4); }
  li ul > li::before { background: none; box-shadow: inset 0 0 0 1px var(--l4); }
  ul > li.task, ol > li.task { padding-left: 24px; }
  ul > li.task::before { content: none; }
  .tick { position: absolute; left: 0; top: calc(.8em - 7px); width: 14px; height: 14px; border-radius: 4px; box-shadow: inset 0 0 0 1px var(--l4); }
  .tick.done::after { content: ''; position: absolute; left: 5px; top: 2px; width: 4px; height: 8px; border: solid var(--l1); border-width: 0 2px 2px 0; transform: rotate(45deg); }
  blockquote { border-left: 2px solid var(--edge); padding-left: 14px; color: var(--l3); }
  hr { border: 0; border-top: 1px solid var(--edge); }
  .md :global(strong) { font-weight: 600; color: var(--l1); }
  .md :global(del) { color: var(--l3); }
  .md :global(a) { color: var(--lamp); overflow-wrap: anywhere; }
  .md :global(.to) { color: var(--l3); overflow-wrap: anywhere; }
  /* A title shows on hover only; the keyboard is told in the line. */
  :global(.lm.mac) .md :global(a:focus-visible)::after { content: ' (' attr(title) ')'; color: var(--l3); overflow-wrap: anywhere; }
  .md :global(code) { font-size: .88em; }
  .code { position: relative; margin-inline: -12px; background: var(--plane); border-radius: var(--r1); }
  li .code, blockquote .code { margin-inline: 0; }
  /* The buttons have their own room, so a long line scrolls beside them, never under them. */
  pre { margin-right: calc(80px + var(--lang)); padding: 16px 12px; overflow-x: auto; line-height: 1.6; }
  :global(.lm.mac) pre code { font-size: 14px; }
  .tools { position: absolute; right: 8px; top: 8px; display: flex; align-items: center; gap: 8px; }
  .lang { font-size: 13px; color: var(--l4); }
  /* As wide as it needs, up to all there is; past that it scrolls by itself, never the page. */
  .table { display: flex; flex-direction: column; width: fit-content; max-width: 100%; }
  .table > .copy { align-self: flex-end; }
  .scroll { overflow-x: auto; overscroll-behavior-x: contain; touch-action: pan-x pan-y; overflow-wrap: normal; }
  table { border-collapse: collapse; line-height: 1.5; font-variant-numeric: tabular-nums; }
  th, td { text-align: left; vertical-align: top; padding: 6px 12px; }
  th:first-child, td:first-child { padding-left: 0; }
  th:last-child, td:last-child { padding-right: 0; }
  th { font-size: 13px; font-weight: 500; color: var(--l3); border-bottom: 1px solid var(--edge); }
  td { border-bottom: 1px solid var(--line); }
  tbody tr:last-child td { border-bottom: 0; }
  th, td > div:not(.long) { white-space: nowrap; }
  /* Words are not squeezed into a sliver: a narrow window scrolls instead. */
  .long { min-width: 24ch; }
  :global(.lm.mac) .copy { height: 32px; font-size: 13px; }
  :global(.lm.phone) .md > :global(* + *) { margin-top: 12px; }
  :global(.lm.phone) .md > ul { padding-left: 4px; }
  :global(.lm.phone) ul > li::before { background: var(--l3); }
  :global(.lm.phone) li ul > li::before { background: none; box-shadow: inset 0 0 0 1px var(--l3); }
  :global(.lm.phone) ul > li.task::before { content: none; }
  :global(.lm.phone) .md :global(code) { background: var(--plane); padding: 1px 5px; border-radius: 5px; font-size: 13px; }
  :global(.lm.phone) .code { margin-inline: 0; border-radius: var(--r2); display: flex; flex-direction: column; }
  :global(.lm.phone) .tools { position: static; justify-content: flex-end; }
  :global(.lm.phone) .lang { margin-right: auto; padding-left: 16px; }
  :global(.lm.phone) .copy { background: none; box-shadow: none; color: var(--lamp); }
  :global(.lm.phone) .table > .copy { padding-right: 0; }
  :global(.lm.phone) pre { margin-right: 0; padding: 0 16px 16px; overscroll-behavior-x: contain; font-size: 13px; }
  :global(.lm.phone) .md pre :global(code) { background: none; padding: 0; }
</style>
