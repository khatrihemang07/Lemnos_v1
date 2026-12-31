<script lang="ts">
  import type { ScreenHost } from '../../../lib/modules/types';
  import type { LedgerData, LedgerView } from '.';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<LedgerData>());
  const place = $derived(host.view<LedgerView>()?.place ?? 'overview');
</script>

{#if !data.overview}
  <p class="quiet" role="status">{host.off ? 'That is not in the saved copy.' : 'Reading'}</p>
{:else if place === 'transactions'}
  <section aria-label="Payments">
    <div class="list">
      {#each data.rows as p (p.id)}
        <button type="button" class="row" onclick={() => host.open(p.id)}>{p.name} {p.amount}</button>
      {/each}
    </div>
  </section>
{:else}
  <p class="quiet">{data.overview.month}</p>
{/if}
