<script lang="ts">
  import { destination, type Inline } from '../lib/markdown';
  let { parts }: { parts: Inline[] } = $props();
</script>

<!-- Written tight: every space here would show. -->
{#snippet run(list: Inline[])}{#each list as p, i (i)}{#if p.type === 'code'}<code>{p.text}</code>{:else if p.type === 'strong'}<strong>{@render run(p.children)}</strong>{:else if p.type === 'em'}<em>{@render run(p.children)}</em>{:else if p.type === 'del'}<del>{@render run(p.children)}</del>{:else if p.type === 'link'}{@const to = destination(p.text, p.href, p.bare)}<a href={p.href} title={to.real} target="_blank" rel="noopener noreferrer">{@render run(p.children)}</a>{#if to.misleads}<span class="to">{` (${to.real})`}</span>{/if}{:else if 'text' in p}{p.text}{/if}{/each}{/snippet}{@render run(parts)}
