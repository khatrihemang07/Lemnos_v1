<!-- A phone tab screen: large title that moves into the bar when scrolled past. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  let { bar, title, tools, children }: { bar: string; title: Snippet; tools?: Snippet; children: Snippet } = $props();
  let col = $state(false);
</script>

<main class="screen" onscroll={(e) => (col = e.currentTarget.scrollTop > 52)}>
  <div class="cbar" class:col aria-hidden="true">{bar}</div>
  <div class="top">
    <h1>{@render title()}</h1>
    {#if tools}<div class="tools">{@render tools()}</div>{/if}
  </div>
  {@render children()}
</main>

<style>
  .screen { position: absolute; inset: 0 0 calc(80px + env(safe-area-inset-bottom)); overflow-y: auto; overflow-x: hidden; overscroll-behavior: contain; padding: env(safe-area-inset-top) 0 24px; animation: lm-in 180ms ease-out; }
  .cbar { position: fixed; left: 0; right: 0; top: 0; z-index: 6; height: calc(64px + env(safe-area-inset-top)); padding: env(safe-area-inset-top) 20px 0; display: flex; align-items: center; background: var(--ground); font-size: 20px; font-weight: 600; color: var(--l1); opacity: 0; visibility: hidden; pointer-events: none; transition: opacity 150ms, visibility 150ms; white-space: nowrap; overflow: hidden; }
  .cbar.col { opacity: 1; visibility: visible; }
  .top { position: relative; }
  .top h1 { font-size: 28px; line-height: 36px; font-weight: 600; letter-spacing: -.01em; padding: 24px 20px 28px; }
  .tools { position: absolute; right: 20px; top: 18px; display: flex; gap: 8px; }
</style>
