<script lang="ts">
  import Segmented from '../../../lib/design/Segmented.svelte';
  import type { ScreenHost } from '../../../lib/modules/types';
  import type { LedgerView } from '.';

  let { host }: { host: ScreenHost } = $props();
  const PLACES = [
    { value: 'overview', label: 'Overview' },
    { value: 'transactions', label: 'Ledger' },
  ];
</script>

<Segmented label="Places of Ledger" options={PLACES} value={host.view<LedgerView>()?.place ?? 'overview'} onchange={(place) => host.setView({ place })} />
