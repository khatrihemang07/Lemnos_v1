<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Sheet from '../activity/Sheet.svelte';
  import { carried } from '../lib/carry';
  import { nameProblem } from './logic';

  let {
    title,
    phone,
    name,
    taken,
    onsave,
    onclose,
  }: {
    title: string;
    phone: boolean;
    name: string;
    taken: string[];
    onsave: (name: string) => void;
    onclose: () => void;
  } = $props();
  const was = carried('rename', (): string => value);
  let value = $state(was ?? untrack(() => name));
  let why = $state('');
  let input = $state<HTMLInputElement>();

  onMount(() => {
    // After the sheet has taken its own focus.
    setTimeout(() => input?.select());
    setTimeout(() => input?.focus());
  });

  function submit(e: SubmitEvent) {
    e.preventDefault();
    why = nameProblem(value, taken);
    if (why) return;
    if (value.trim() !== name) onsave(value.trim());
    onclose();
  }
</script>

<Sheet {title} {phone} {onclose}>
  <form class="se-sheet se-form" novalidate onsubmit={submit}>
    <label class="se-field"><span>Name</span><input bind:this={input} bind:value autocomplete="off" spellcheck="false" />{#if why}<em role="alert">{why}</em>{/if}</label>
    <button type="submit" class="se-btn se-main se-wide">Save</button>
  </form>
</Sheet>
