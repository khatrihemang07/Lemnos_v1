<!-- One of a few: segments on the Mac, a row that opens a sheet on a phone. -->
<script lang="ts">
  import Sheet from '../activity/Sheet.svelte';

  let {
    id,
    name,
    help = '',
    options,
    value,
    phone,
    lit = false,
    onchange,
  }: {
    id: string;
    name: string;
    help?: string;
    options: [string, string][];
    value: string;
    phone: boolean;
    lit?: boolean;
    onchange: (value: string) => void;
  } = $props();
  let open = $state(false);
  const label = $derived(options.find((o) => o[0] === value)?.[1] ?? '');
</script>

{#snippet radios(cls: string)}
  <fieldset class={cls}>
    <legend class="se-sr">{name}</legend>
    {#each options as [v, text] (v)}
      <!-- The sheet goes when the choice has arrived: a browser updates the page between a
        radio's `click` and its `change`, and a radio already gone never says the second. -->
      <label><input type="radio" name="se-{id}" value={v} checked={v === value} onchange={() => { onchange(v); open = false; }} onclick={() => v === value && (open = false)} /><span>{text}</span></label>
    {/each}
  </fieldset>
{/snippet}

{#if phone}
  <button class="se-row se-tap" class:se-lit={lit} data-row={id} data-k={id} aria-haspopup="dialog" onclick={() => (open = true)}>
    <span class="se-txt"><span class="se-name">{name}</span><span class="se-help">{label}</span></span>
    <svg class="se-ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
  </button>
  {#if open}
    <Sheet title={name} {phone} onclose={() => (open = false)}><div class="se-sheet">{@render radios('se-radios')}</div></Sheet>
  {/if}
{:else}
  <div class="se-row" class:se-lit={lit} data-row={id}>
    <div class="se-txt"><span class="se-name">{name}</span>{#if help}<span class="se-help">{help}</span>{/if}</div>
    {@render radios('se-seg')}
  </div>
{/if}
