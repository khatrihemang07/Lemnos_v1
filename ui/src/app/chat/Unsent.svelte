<!-- Why the words back in a box were not sent. -->
<script lang="ts">
  import { useShell } from '../lib/shell.svelte';

  let { box }: { box: string } = $props();
  const shell = useShell();
  const why = $derived(shell.store.unsent[box]);
</script>

{#if why}<p class="unsent" role="status">{why}</p>{/if}

<style>
  .unsent { font-size: 13px; color: var(--need); padding: 4px 0 8px; }
</style>
