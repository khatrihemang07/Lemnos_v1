<script lang="ts">
  import type { BodyHost } from '../../../lib/modules/types';
  import Field from '../../../modules/Field.svelte';

  let { host }: { host: BodyHost } = $props();
</script>

<Field {host} id="links" draft="errands:new:links" label="Links" rows={4} first />
