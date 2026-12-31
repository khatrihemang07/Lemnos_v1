<!-- One page: its own scrolling, and on a phone the bar that keeps the title once it scrolls away. -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    title,
    phone,
    inner = false,
    bar = true,
    el = $bindable(),
    children,
  }: {
    title: string;
    phone: boolean;
    /** The page scrolls its own parts (Activity on the Mac). */
    inner?: boolean;
    bar?: boolean;
    el?: HTMLDivElement;
    children: Snippet;
  } = $props();
  let collapsed = $state(false);
</script>

<div class="lm-screen" class:phone class:inner>
  {#if phone && bar}<div class="lm-cbar" class:on={collapsed} aria-hidden="true">{title}</div>{/if}
  <div class="lm-scroll" bind:this={el} onscroll={(e) => (collapsed = e.currentTarget.scrollTop > 52)}>
    {@render children()}
  </div>
</div>

<style>
  .lm-screen { position: relative; height: 100%; min-height: 0; }
  .lm-scroll { position: absolute; inset: 0; overflow-y: auto; overscroll-behavior: contain; scrollbar-gutter: stable both-edges; }
  .inner > .lm-scroll { overflow: hidden; scrollbar-gutter: auto; }
  .phone > .lm-scroll { top: env(safe-area-inset-top); overflow-y: auto; padding-bottom: 24px; scrollbar-gutter: auto; }
  .lm-cbar { position: absolute; left: 0; right: 0; top: 0; z-index: 6; height: calc(64px + env(safe-area-inset-top)); padding: env(safe-area-inset-top) 20px 0; display: flex; align-items: center; background: var(--ground); font-size: 20px; font-weight: 600; color: var(--l1); opacity: 0; visibility: hidden; pointer-events: none; transition: opacity 150ms, visibility 150ms; white-space: nowrap; overflow: hidden; }
  .lm-cbar.on { opacity: 1; visibility: visible; }
</style>
