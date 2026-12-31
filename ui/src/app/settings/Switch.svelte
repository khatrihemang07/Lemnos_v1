<!-- A row with a switch: on a phone the whole row is the switch. -->
<script lang="ts">
  let {
    id,
    name,
    help = '',
    checked,
    phone,
    lit = false,
    onchange,
  }: {
    id: string;
    name: string;
    help?: string;
    checked: boolean;
    phone: boolean;
    lit?: boolean;
    onchange: (on: boolean) => void;
  } = $props();
</script>

{#if phone}
  <button class="se-row se-tap" class:se-lit={lit} data-row={id} data-k={id} role="switch" aria-checked={checked} onclick={() => onchange(!checked)}>
    <span class="se-txt"><span class="se-name">{name}</span>{#if help}<span class="se-help">{help}</span>{/if}</span>
    <span class="se-sw" aria-hidden="true"><i></i></span>
  </button>
{:else}
  <div class="se-row" class:se-lit={lit} data-row={id}>
    <div class="se-txt"><span class="se-name" id="se-l-{id}">{name}</span>{#if help}<span class="se-help" id="se-h-{id}">{help}</span>{/if}</div>
    <button class="se-swb" data-k={id} role="switch" aria-checked={checked} aria-labelledby="se-l-{id}" aria-describedby={help ? `se-h-${id}` : undefined} onclick={() => onchange(!checked)}>
      <span class="se-sw" aria-hidden="true"><i></i></span>
    </button>
  </div>
{/if}
