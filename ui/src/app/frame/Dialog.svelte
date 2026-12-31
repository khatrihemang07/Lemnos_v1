<!-- One small question: a new name, a folder, or whether to delete. -->
<script lang="ts">
  import { carried } from '../lib/carry';
  import { overlay } from '../lib/overlay';
  import { useShell } from '../lib/shell.svelte';
  const shell = useShell();
  let value = $state('');
  let typed = carried('dialog', () => (shell.ask ? value : undefined));
  let el = $state<HTMLDialogElement>();
  let back: HTMLElement | null = null;
  $effect(() => {
    const ask = shell.ask;
    if (ask && el) {
      back = document.activeElement as HTMLElement | null;
      value = typed ?? ask.value ?? '';
      typed = undefined;
      el.querySelector<HTMLElement>('input, [data-cancel]')?.focus();
      return () => back?.isConnected && back.focus?.({ preventScroll: true });
    }
  });
  $effect(() => {
    if (shell.ask?.still && !shell.ask.still()) shell.ask = null;
  });
  function done(e: Event) {
    e.preventDefault();
    const ask = shell.ask;
    shell.ask = null;
    ask?.run(value);
  }
  function keys(e: KeyboardEvent) {
    if (!shell.ask) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopImmediatePropagation();
      shell.ask = null;
    } else if (e.key === 'Tab') {
      // Focus stays inside the question.
      const all = [...el!.querySelectorAll<HTMLElement>('input, button')];
      const next = all[(all.indexOf(document.activeElement as HTMLElement) + (e.shiftKey ? -1 : 1) + all.length) % all.length];
      e.preventDefault();
      next?.focus();
    }
  }
</script>

<svelte:window onkeydowncapture={keys} />

{#if shell.ask}
  <div use:overlay class="scrim">
    <dialog open aria-modal="true" aria-label={shell.ask.title} bind:this={el}>
      <form onsubmit={done}>
        <h2>{shell.ask.title}</h2>
        {#if shell.ask.text}<p>{shell.ask.text}</p>{/if}
        {#if shell.ask.value !== undefined}<input bind:value aria-label={shell.ask.title} autocomplete="off" spellcheck="false" />{/if}
        <div class="row">
          <button type="button" class="btn" data-cancel onclick={() => (shell.ask = null)}>Cancel</button>
          <button type="submit" class="btn main" class:danger={shell.ask.danger}>{shell.ask.confirm}</button>
        </div>
      </form>
    </dialog>
  </div>
{/if}

<style>
  .scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 30; display: flex; flex-direction: column; align-items: center; justify-content: center; padding: calc(var(--safe-top) + 20px) 20px calc(var(--safe-bottom) + var(--keyboard) + 20px); }
  dialog { position: static; border: 0; width: 100%; max-width: 420px; max-height: 100%; overflow-y: auto; padding: 24px; border-radius: var(--r3); background: var(--raised); color: var(--l2); box-shadow: var(--shadow); }
  form { display: grid; grid-template-columns: minmax(0, 1fr); gap: 16px; }
  h2, p { overflow-wrap: anywhere; }
  input { width: 100%; padding: 10px 12px; border-radius: var(--r1); background: var(--plane); box-shadow: 0 0 0 1px var(--edge); color: var(--l1); font-size: 16px; }
  .row { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; }
  .row :global(.btn) { max-width: 100%; white-space: normal; height: auto; min-height: 32px; text-align: center; }
  :global(.lm.phone) .row :global(.btn) { min-height: 48px; }
  .danger { background: var(--need) !important; color: var(--ground) !important; }
</style>
