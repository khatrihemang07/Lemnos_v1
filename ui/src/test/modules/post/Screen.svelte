<!-- The list, a search, and the open post, which this screen shows itself. -->
<script lang="ts">
  import { tick, untrack } from 'svelte';
  import type { ScreenHost } from '../../../lib/modules/types';
  import type { Thread } from '../../fake-post';
  import type { PostData } from '.';
  import Reader from './Reader.svelte';

  let { host }: { host: ScreenHost } = $props();
  const data = $derived(host.data<PostData>());
  let open = $state<string | null>(null);
  /** Asked to reply as it was opened. */
  let replying = $state(false);
  let searching = $state(false);

  // A post asked for from Home, Activity or the command menu is shown here.
  $effect(() => {
    const view = host.view<{ open?: string; reply?: boolean }>();
    const id = view?.open;
    if (!id) return;
    untrack(() => {
      replying = !!view.reply;
      host.setView({ open: undefined, reply: undefined }, { keepPages: true });
      open = id;
      // After the shell has put the focus on the place gone to.
      setTimeout(() => document.querySelector<HTMLElement>('.reader')?.focus());
    });
  });
  function close() {
    const was = open;
    open = null;
    void tick().then(() => document.querySelector<HTMLElement>(`[data-item="${was}"]`)?.focus());
  }
  $effect(() => {
    if (open)
      return untrack(() =>
        host.wayBack(() => {
          close();
          return true;
        }),
      );
  });
  function keys(e: KeyboardEvent) {
    if (e.key !== 'Escape' || e.defaultPrevented || host.covered || !open) return;
    e.preventDefault();
    close();
  }
</script>

<svelte:window onkeydowncapture={keys} />

{#snippet rows(threads: Thread[], name: string)}
  <section aria-label={name}>
    <div class="list">
      {#each threads as t (t.id)}
        <button type="button" class="row" data-item={t.id} onclick={() => (open = t.id)}>{t.who} {t.subject}</button>
      {/each}
    </div>
  </section>
{/snippet}

<div class="fpost">
  <div class="f-list">
    <h1 class="sr">Post</h1>
    <h2>Inbox</h2>
    <p>{data.unread} unread</p>
    <button type="button" class="ibtn" onclick={() => (searching = true)}>Search</button>
    <button type="button" class="ibtn" disabled={host.off} onclick={() => host.open('new:post')}>Write a post</button>
    {#if searching}
      <input class="field" type="search" aria-label="Search post" value={data.q} oninput={(e) => host.setView({ q: e.currentTarget.value })} />
    {/if}
    {#if data.q}
      {@render rows(data.found, 'Found')}
    {:else if data.rows.length}
      {@render rows(data.rows, 'Posts')}
    {:else}
      <div class="empty"><h2>Your inbox is empty</h2></div>
    {/if}
  </div>
  {#if open}
    {#key open}<Reader {host} id={open} reply={replying} />{/key}
  {/if}
</div>
