<script lang="ts">
  import type { Inline } from '../lib/markdown';
  let { parts }: { parts: Inline[] } = $props();
</script>

{#each parts as p, i (i)}{#if p.type === 'code'}<code>{p.text}</code>{:else if p.type === 'strong'}<strong>{p.text}</strong>{:else if p.type === 'em'}<em>{p.text}</em>{:else if p.type === 'link'}<a href={p.href} target="_blank" rel="noopener noreferrer">{p.text}</a>{:else}{p.text}{/if}{/each}
