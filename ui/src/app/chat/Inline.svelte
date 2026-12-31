<script lang="ts">
  import { destination, type Inline } from '../lib/markdown';
  let { parts }: { parts: Inline[] } = $props();
</script>

{#each parts as p, i (i)}{#if p.type === 'code'}<code>{p.text}</code>{:else if p.type === 'strong'}<strong>{p.text}</strong>{:else if p.type === 'em'}<em>{p.text}</em>{:else if p.type === 'link'}{@const to = destination(p.text, p.href)}<a href={p.href} title={to.real} target="_blank" rel="noopener noreferrer">{p.text}</a>{#if to.misleads}<span class="to">{` (${to.real})`}</span>{/if}{:else}{p.text}{/if}{/each}
