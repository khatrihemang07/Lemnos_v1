<script lang="ts">
  import type { BodyHost, ItemRead } from '../../../lib/modules/types';
  import type { Payment } from '../../fake-ledger';

  let { host, read }: { host: BodyHost; read?: ItemRead<Payment> } = $props();
</script>

{#if read?.value}
  <button type="button" class="chip" disabled={host.off}>Category: {read.value.category}</button>
{/if}
