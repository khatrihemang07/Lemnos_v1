<script lang="ts">
  import { onMount } from 'svelte';
  import type { MacAccess } from '../../lib/client/transport';
  import type { Model } from './model.svelte';

  let { model, lit }: { model: Model; lit: string | null } = $props();
  const controls = $derived(model.client.access);
  let status = $state.raw<MacAccess | null>(null);
  const ROWS: [keyof MacAccess, string][] = [
    ['fullDisk', 'Full Disk Access'],
    ['accessibility', 'Accessibility'],
    ['screenRecording', 'Screen Recording'],
  ];
  const read = () =>
    void model.attempt(async () => {
      status = await controls!.status();
    });

  onMount(() => {
    if (!controls) return;
    read();
    return controls.onChanged(read);
  });
</script>

{#if controls && status}
  <section class="se-group" class:se-lit={lit === 'macAccess'} data-row="macAccess">
    <h2>Mac access</h2>
    <div class="se-card">
      {#each ROWS as [place, name] (place)}
        <div class="se-row">
          <div class="se-txt"><span class="se-name">{name}</span>{#if place === 'accessibility'}<span class="se-help">Recent macOS calls it System & App Protection Override.</span>{/if}</div>
          {#if !status[place]}
            <button class="se-btn" aria-label="Open settings for {name}" onclick={() => void model.attempt(() => controls.open(place))}>Open settings</button>
          {/if}
          <span class="se-val">{status[place] ? 'On' : 'Off'}</span>
        </div>
      {/each}
    </div>
    <p class="se-note">Work an AI does counts as Lemnos, so macOS asks once for each place unless the access is on. Any AI run, also one started from a phone, can then read private data and control apps. Lemnos may need a restart after you switch one.</p>
  </section>
{/if}
