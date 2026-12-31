<!-- The handle between list and detail, shared by Chat, Activity and Settings. -->
<script lang="ts">
  import { keeps } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';

  const shell = useShell();
  const MIN = 220, MAX = 440, DEF = 280, HIDE = 180;
  const read = () => {
    try {
      return +(localStorage.getItem('lemnos-list') || 0) || DEF;
    } catch {
      return DEF;
    }
  };
  let width = $state(read());
  let drag = $state(false);
  let el = $state<HTMLDivElement>();
  const tucked = $derived(shell.place === 'chat' && shell.nolist);

  $effect(() => {
    (el?.closest('.lm') as HTMLElement | null)?.style.setProperty('--list-w', `${width}px`);
  });
  function set(w: number) {
    width = Math.round(Math.max(MIN, Math.min(MAX, w)));
    if (!keeps(shell.store.device)) return;
    try {
      localStorage.setItem('lemnos-list', String(width));
    } catch {}
  }
  const hide = (on: boolean) => {
    if (shell.place === 'chat') shell.nolist = on;
  };
  function move(e: PointerEvent) {
    if (!drag) return;
    const stage = el!.parentElement!.getBoundingClientRect();
    const app = el!.closest('.lm') as HTMLElement;
    const m = Math.max(24, Math.min(72, innerWidth * 0.04));
    const frame = Math.min(1520, innerWidth - (app.classList.contains('rail') ? 168 : 0) - 2 * m);
    const w = e.clientX - (stage.left + (stage.width - frame) / 2) - 20;
    if (shell.place === 'chat' && w < HIDE) return hide(true);
    hide(false);
    set(w);
  }
  function keys(e: KeyboardEvent) {
    const d = e.key === 'ArrowLeft' ? -16 : e.key === 'ArrowRight' ? 16 : 0;
    if (!d) return;
    e.preventDefault();
    e.stopPropagation();
    if (tucked) {
      if (d > 0) hide(false);
      return;
    }
    set(width + d);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="sizer"
  class:tucked
  class:drag
  bind:this={el}
  role="separator"
  tabindex="0"
  aria-orientation="vertical"
  aria-label="List width"
  aria-valuemin={MIN}
  aria-valuemax={MAX}
  aria-valuenow={width}
  onpointerdown={(e) => { if (e.button) return; e.preventDefault(); e.currentTarget.setPointerCapture(e.pointerId); drag = true; }}
  onpointermove={move}
  onpointerup={() => (drag = false)}
  onlostpointercapture={() => (drag = false)}
  ondblclick={() => { hide(false); set(DEF); }}
  onkeydown={keys}
></div>

<style>
  .sizer { position: absolute; z-index: 3; top: var(--body); bottom: var(--bottom); width: 9px; left: calc((100% - var(--frame)) / 2 + var(--list) + var(--gap) / 2 - 4px); cursor: col-resize; touch-action: none; outline: 0; }
  .tucked { left: calc((100% - var(--frame)) / 2 - 24px); }
  .sizer::after { content: ''; position: absolute; left: 4px; top: 0; bottom: 0; width: 1px; background: var(--edge); opacity: 0; }
  @media (hover: hover) and (pointer: fine) { .sizer:hover::after, .sizer:focus-visible::after, .drag::after { opacity: 1; } }
  .sizer:focus-visible::after, .drag::after { background: var(--lamp); }
  .drag { user-select: none; }
</style>
