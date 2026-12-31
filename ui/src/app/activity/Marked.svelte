<!-- Text with what was searched for marked. -->
<script lang="ts">
  import { highlight } from './logic';

  let { text, q = '' }: { text: string; q?: string } = $props();
</script>

{#each highlight(text, q) as part}{#if part.hit}<mark>{part.t}</mark>{:else}{part.t}{/if}{/each}
