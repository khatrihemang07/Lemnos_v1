<!-- What you said: one quiet row the width of the conversation, who answered it beside it. -->
<script lang="ts">
  let { text, meta, turn }: { text: string; meta?: string; turn?: string } = $props();
  let words = $state<HTMLDivElement>();
  let long = $state(false);
  let all = $state(false);
  $effect(() => {
    void text;
    const el = words;
    if (!el) return;
    // Where nothing is laid out yet, its lines are counted.
    const measure = () => {
      if (!all) long = el.clientHeight ? el.scrollHeight > el.clientHeight + 4 : text.split('\n').length > 6;
    };
    measure();
    if (typeof ResizeObserver === 'undefined') return;
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  });
</script>

<div class="you" data-turn={turn}><div class="said"><div class="text" class:clamp={!all} bind:this={words}>{text}</div>{#if long}<button class="more" aria-expanded={all} onclick={() => (all = !all)}>{all ? 'Show less' : 'Show all'}</button>{/if}</div>{#if meta}<span class="meta">{meta}</span>{/if}</div>

<style>
  .you { display: flex; align-items: baseline; gap: 16px; margin: 0 -12px; padding: 8px 12px; border-radius: var(--r2); background: var(--plane); color: var(--l2); overflow-wrap: anywhere; }
  .said { flex: 1; }
  .text { white-space: pre-wrap; max-width: 70ch; }
  .clamp { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 6; line-clamp: 6; overflow: hidden; }
  .more { display: block; font-size: 13px; color: var(--l3); padding-top: 4px; }
  .meta { flex: none; font-size: 13px; color: var(--l4); white-space: nowrap; }
  :global(.lm.phone) .you { display: block; margin: 16px -12px; }
  :global(.lm.phone) .meta { display: block; text-align: right; white-space: normal; padding-top: 4px; }
  :global(.lm.phone) .more { min-height: 48px; }
</style>
