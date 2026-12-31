<!-- This module's share of AI use: asked again for the period, with a way into the module. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { ScreenHost } from '../../../lib/modules/types';
  import { money } from '../../../settings/ai-usage';

  let { host, period, read, open }: { host: ScreenHost; period: 'month' | 'all'; read: unknown; open: () => void } =
    $props();
  let costs = $state.raw<{ sent: number; sentUsd: number } | null>(null);
  $effect(() => {
    void read;
    const of = period;
    untrack(() => host.query('costs', { period: of })).then(
      (got) => {
        costs = got as typeof costs;
      },
      () => {
        costs = null;
      },
    );
  });
  function show() {
    host.setView({ sort: 'cost' });
    open();
  }
</script>

{#if costs?.sent}
  <div class="group" role="group" aria-label="Applications">
    <h3>Applications</h3>
    <p>{costs.sent} sent, {money(costs.sentUsd)}</p>
    <button type="button" class="btn" onclick={show}>Show them, dearest first</button>
  </div>
{/if}
