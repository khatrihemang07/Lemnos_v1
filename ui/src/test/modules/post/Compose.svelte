<script lang="ts">
  import { untrack } from 'svelte';
  import type { BodyHost } from '../../../lib/modules/types';
  import Field from '../../../modules/Field.svelte';

  let { host }: { host: BodyHost } = $props();
  // What was being written is where typing goes on; a new post starts at who it is for.
  const begun = untrack(() => !!host.draft('post:new:post:body')?.trim());
</script>

<Field {host} id="c-to" draft="post:new:post:to" label="To" inputmode="email" autocapitalize="off" first={!begun} />
<Field {host} id="c-subject" draft="post:new:post:subject" label="Subject" enterkeyhint="enter" />
<Field {host} id="c-body" draft="post:new:post:body" label="Message" rows={5} first={begun} />
