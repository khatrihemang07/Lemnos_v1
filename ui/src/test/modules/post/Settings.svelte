<!-- A summary row that leads to a subpage, a button, and then the engine's settings. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import LinkRow from '../../../settings/LinkRow.svelte';
  import { modulePane } from '../../../shell/settings-index';
  import { useApp } from '../../../shell/store.svelte';
  import type { PostData } from '.';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet } = $props();
  const app = useApp();
  const box = $derived((app.moduleData('post') as PostData).postbox);
  const connected = $derived(box?.status.state === 'ready');
  const standing = $derived(
    !box
      ? 'Reading'
      : box.status.state === 'disconnected'
        ? 'Not connected'
        : box.status.state === 'signed_out'
          ? `Signed out. ${box.status.reason}`
          : `${box.address}. Connected.`,
  );
  async function change(name: string) {
    await app.attempt(async () => {
      await app.quietly('post', name, null);
      await app.refresh();
    });
  }
</script>

{#if subpage === 'google'}
  <div class="group" data-set="Google account">
    <h3 class="sr">Google account</h3>
    <p>{standing}</p>
    {#if connected}<button type="button" class="btn danger" onclick={() => change('disconnect')}>Disconnect</button>{/if}
  </div>
{:else}
  <div class="group">
    <LinkRow to={modulePane('post', 'google')} name="Google account" summary={standing} />
  </div>
  {#if connected}<button type="button" class="btn" onclick={() => change('check_now')}>Check now</button>{/if}
  {@render rest?.()}
{/if}
