<script lang="ts">
  import { tick } from 'svelte';
  import { carried } from '../lib/carry';
  import Sheet from '../activity/Sheet.svelte';
  import Choice from './Choice.svelte';
  import MacAccess from './MacAccess.svelte';
  import type { CoreSettings } from './engine';
  import { size } from './logic';
  import type { Model } from './model.svelte';

  let { model, phone, lit }: { model: Model; phone: boolean; lit: string | null } = $props();
  const was = carried('wipe', (): { wiping: boolean; typed: string } => ({ wiping, typed }));
  let wiping = $state(was?.wiping ?? false);
  let typed = $state(was?.typed ?? '');
  let exporting = $state(false);
  let input = $state<HTMLInputElement>();
  const ok = $derived(typed.trim().toLowerCase() === 'delete');
  const stored = (bytes: number | undefined) => (bytes === undefined ? 'not known' : size(bytes));

  async function exportAll() {
    exporting = true;
    await model.attempt(async () => {
      const where = await model.client.act('export', {});
      // From a browser the file is on the Mac, not here.
      const there = model.client.device().companion ? 'on your Mac ' : '';
      model.toast(typeof where === 'string' ? `Exported ${there}to ${where}` : 'Exported');
    });
    exporting = false;
  }
  async function openWipe() {
    typed = '';
    wiping = true;
    await tick();
    input?.focus();
  }
  async function wipe(e: SubmitEvent) {
    e.preventDefault();
    if (!ok) return;
    wiping = false;
    await model.attempt(async () => {
      await model.client.act('deleteAll', {});
      model.storage = await model.engine.call('storage_info', null);
      model.toast('All chats and what the AI did in them deleted');
    });
  }
</script>

<section class="se-group" class:se-lit={lit === 'stored'} data-row="stored">
  <h2>What is stored</h2>
  <div class="se-card">
    {#each [['Chats, steps and changed files', stored(model.storage?.chats)], ['Activity history', stored(model.storage?.activity)], ['Settings and keys', stored(model.storage?.settings)]] as [name, value] (name)}
      <div class="se-row"><div class="se-txt"><span class="se-name">{name}</span></div><span class="se-val">{value}</span></div>
    {/each}
  </div>
  <p class="se-note">All of it is kept on this Mac{#if model.info}, in <code>{model.info.dataFolder}</code>{/if}. What you ask an AI, and the files it reads, are sent to that AI's service.</p>
</section>
{#if model.client.device().kind === 'mac'}<MacAccess {model} {lit} />{/if}
<section class="se-group">
  <h2>History</h2>
  <div class="se-card">
    <Choice {phone} id="keepActivity" name="Keep step details for" help="Then only the output, thinking and diffs of old steps are removed. Messages, answers and runs stay." lit={lit === 'keepActivity'} options={[['forever', 'Forever'], ['year', '1 year'], ['days90', '90 days']]} value={model.settings!.keepActivity} onchange={(v) => void model.set({ keepActivity: v as CoreSettings['keepActivity'] })} />
  </div>
</section>
<section class="se-group">
  <h2>Your data</h2>
  <div class="se-card">
    <div class="se-row" class:se-lit={lit === 'export'} data-row="export">
      <div class="se-txt"><span class="se-name">Export</span><span class="se-help">One file with your chats and what the AI did in them</span></div>
      <button class="se-btn" aria-disabled={exporting || undefined} onclick={() => !exporting && exportAll()}>Export</button>
    </div>
    <div class="se-row" class:se-lit={lit === 'wipe'} data-row="wipe">
      <div class="se-txt"><span class="se-name">Delete all</span><span class="se-help">Every chat and what the AI did in it. Your files are not touched</span></div>
      <button class="se-btn se-danger" onclick={openWipe}>Delete all</button>
    </div>
  </div>
</section>

{#if wiping}
  <Sheet title="Delete all" {phone} onclose={() => (wiping = false)}>
    <form class="se-sheet se-form" onsubmit={wipe}>
      <p>This deletes every chat on this Mac, with everything the AI did in it. It cannot be undone. Your files, earlier exports and the list of app and device events stay.</p>
      <label class="se-field"><span>Type "delete" to confirm</span><input bind:this={input} bind:value={typed} type="text" autocomplete="off" autocapitalize="off" spellcheck="false" /></label>
      <button type="submit" class="se-btn se-danger se-wide" disabled={!ok}>Delete all</button>
    </form>
  </Sheet>
{/if}
