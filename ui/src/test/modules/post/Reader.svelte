<script lang="ts">
  import { untrack } from 'svelte';
  import type { ScreenHost } from '../../../lib/modules/types';

  let { host, id, reply }: { host: ScreenHost; id: string; reply: boolean } = $props();
  const shown = $derived(host.item(id));
  const view = $derived(shown.view);
  $effect(() => {
    const of = id;
    host.covered;
    untrack(() => host.want(of));
  });
  let asked = untrack(() => reply);
  $effect(() => {
    const action = view?.actions.find((a) => a.label === 'Reply');
    if (!asked || !action) return;
    asked = false;
    untrack(() => shown.run(action));
  });
</script>

<div class="reader" role="region" aria-label="Open post" tabindex="-1">
  {#if view}
    {@const Body = view.body.component}
    <h3>{view.title}</h3>
    <Body {...view.body.props} host={shown.host} />
    {#if host.off}<p>{host.offReason}</p>{/if}
    <div class="actions">
      {#each view.actions as action (action.label)}
        <button type="button" class="btn" disabled={host.off && !!action.act} onclick={() => shown.run(action)}>{action.label}</button>
      {/each}
    </div>
  {/if}
</div>
