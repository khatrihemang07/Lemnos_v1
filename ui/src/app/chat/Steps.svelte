<!-- A run's steps, in What it did and in the chat. While it works each shows its command and the
     last lines of what it says; afterwards each opens. -->
<script lang="ts">
  import type { RunRow, Step } from '../lib/contract';
  import Icon, { type IconName } from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { counting, duration } from '../lib/words';
  import { stopped } from './summary';

  let { run, steps, live = false, inline = false, now, part = false }: { run?: RunRow; steps: Step[]; live?: boolean; /** In the conversation: closer and quieter. */ inline?: boolean; /** What is said to be going on between two steps. */ now?: string; part?: boolean } = $props();
  const shell = useShell();
  // All of them are shown: earlier pages are read.
  $effect(() => {
    if (run && steps.length < run.steps) void shell.store.fill(run.chat, run.id);
  });
  const opened = (s: Step, e: Event) => {
    if (run && s.cut && (e.currentTarget as HTMLDetailsElement).open) void shell.store.whole(run.chat, s.id);
  };
  const count = $derived(Math.max(steps.length, run?.steps ?? 0));
  const took = (s: Step) => (s.ended ? duration(s.ended - s.began) : counting(shell.store.now - s.began));
  const ICONS: Record<string, IconName> = { think: 'think', read: 'read', change: 'edit', run: 'run', web: 'web' };
  const more = (s: Step) => s.command || s.output || s.reason || s.thinking || s.links?.length || s.cut;
  const note = (s: Step) => (s.state === 'failed' ? ', failed' : s.state === 'blocked' ? ', blocked' : '');
  const tail = (text: string) => text.trimEnd().split('\n').slice(-4).join('\n');
</script>

{#snippet line(s: Step)}
  <span class="label">{#if shell.phone && !inline}<Icon name={ICONS[s.kind] ?? 'read'} />{/if}<span>{s.label}{#if stopped(run, s)}, stopped{:else if note(s)}<b class="del">{note(s)}</b>{/if}</span></span><span class="when">{took(s)}</span>
{/snippet}

{#if steps.length < count}<p class="sub">Reading {count - steps.length} earlier {count - steps.length === 1 ? 'step' : 'steps'}</p>{/if}
<ul class="tl" class:inline class:live>
  {#each steps as s (s.id)}
    <li class:cur={live && s.state === 'working'}>
      {#if live}
        <div class="plain">{@render line(s)}</div>
        {#if s.command}<pre class="command">{s.command}</pre>{/if}
        {#if s.output}<pre class="tail">{tail(s.output)}</pre>{/if}
        {#if s.thinking}<p class="thought">{s.thinking}</p>{/if}
      {:else if more(s)}
        <details ontoggle={(e) => opened(s, e)}>
          <summary>{@render line(s)}</summary>
          {#if s.command}<pre>{s.command}</pre>{/if}
          {#if s.output}<pre>{s.output}{#if s.exitCode}
exit {s.exitCode}{/if}</pre>{/if}
          {#if s.thinking}<p class="sub">{s.thinking}</p>{/if}
          {#if s.reason}<p class="sub">{s.reason}</p>{/if}
          {#each s.links ?? [] as l (l.url)}
            <p class="sub">{#if /^https?:/.test(l.url)}<a href={l.url} target="_blank" rel="noopener noreferrer">{l.title || l.url}</a>{:else}{l.title}{/if}</p>
          {/each}
          {#if s.trimmed}<p class="sub">Its output was removed by your keeping setting.</p>{/if}
          {#if s.cut}<p class="sub">Reading the rest</p>{/if}
        </details>
      {:else}
        <div class="plain">{@render line(s)}</div>
      {/if}
    </li>
  {/each}
  {#if live && !part && !steps.some((s) => s.state === 'working')}
    <li class="cur"><div class="plain"><span class="label"><span>{now ?? 'Working'}</span></span></div></li>
  {/if}
</ul>

<style>
  li { padding: 12px var(--pad, 0px); line-height: 24px; border-bottom: 1px solid var(--line); color: var(--l1); overflow-wrap: anywhere; }
  summary, .plain { display: flex; justify-content: space-between; gap: 16px; }
  summary { cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  .when { flex: none; color: var(--l3); white-space: nowrap; }
  pre { margin-top: 8px; padding: 8px 12px; background: var(--ground); border-radius: var(--r1); white-space: pre-wrap; max-height: 240px; overflow: auto; }
  a { color: var(--lamp); }
  :global(.lm.phone) li { border: 0; min-height: 48px; display: grid; grid-template-columns: minmax(0, 1fr); align-content: center; font-size: 16px; }
  :global(.lm.phone) summary, :global(.lm.phone) .plain { align-items: center; min-height: 48px; }
  :global(.lm.phone) .label { display: flex; gap: 16px; align-items: center; }
  :global(.lm.phone) .label :global(svg.ic) { width: 20px; height: 20px; color: var(--l3); }
  :global(.lm.phone) .when { font-size: 13px; }

  .inline { font-size: 14px; }
  .inline li, :global(.lm.phone) .inline li { border: 0; padding: 4px 0; min-height: 0; font-size: 14px; color: var(--l3); }
  :global(.lm.phone) .inline summary, :global(.lm.phone) .inline .plain { min-height: 48px; }
  .inline pre { margin-top: 4px; background: var(--plane); font-size: 13px; line-height: 20px; }
  .live pre { white-space: pre; overflow-x: auto; overflow-y: hidden; }
  .thought { color: var(--l4); white-space: pre-wrap; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 4; line-clamp: 4; overflow: hidden; }
  .live li.cur { color: var(--l1); }
  .live li.cur .label > span { font-weight: 600; }
  .live li.cur .label::before { content: ''; flex: none; align-self: center; width: 8px; height: 4px; border-radius: 2px; margin-right: 8px; background: var(--lamp); animation: lm-pulse 1.4s ease-in-out infinite; }
  .live .label { display: flex; min-width: 0; }
  :global(.lm.phone) .inline .label { gap: 0; }
</style>
