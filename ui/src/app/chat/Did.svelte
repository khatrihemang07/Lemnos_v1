<!-- What it did: every reported step of one run, then the files. -->
<script lang="ts">
  import type { RunRow, Step } from '../lib/contract';
  import { reported } from '../lib/conversation';
  import Icon, { type IconName } from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { counting, duration, profileName } from '../lib/words';

  let { run, steps, total = false }: { run?: RunRow; steps: Step[]; total?: boolean } = $props();
  const shell = useShell();
  // All of them are opened: earlier pages are read.
  $effect(() => {
    if (run && steps.length < run.steps) void shell.store.fill(run.chat, run.id);
  });
  const opened = (s: Step, e: Event) => {
    if (run && s.cut && (e.currentTarget as HTMLDetailsElement).open) void shell.store.whole(run.chat, s.id);
  };
  const files = $derived(reported(steps, run));
  const count = $derived(Math.max(steps.length, run?.steps ?? 0));
  const took = (s: Step) => (s.ended ? duration(s.ended - s.began) : counting(shell.store.now - s.began));
  const all = $derived(!run ? '' : run.ended ? duration(run.ended - run.began) : counting(shell.store.now - run.began));
  const cost = $derived(
    run?.usage?.usd === undefined
      ? 'cost not reported'
      : `${run.usage.estimated ? 'about ' : ''}$${run.usage.usd.toFixed(2)}`,
  );
  const ICONS: Record<string, IconName> = { think: 'think', read: 'read', change: 'edit', run: 'run', web: 'web' };
  const more = (s: Step) => s.command || s.output || s.reason || s.thinking || s.links?.length || s.cut;
  const note = (s: Step) => (s.state === 'failed' ? ', failed' : s.state === 'blocked' ? ', blocked' : '');
</script>

{#snippet line(s: Step)}
  <span class="label">{#if shell.phone}<Icon name={ICONS[s.kind] ?? 'read'} />{/if}<span>{s.label}{#if note(s)}<b class="del">{note(s)}</b>{/if}</span></span>
  <span class="when">{took(s)}</span>
{/snippet}

<p class="sub">
  {#if total && run}{profileName(shell.store.profiles, run.profile, run.harness)}{' '}·{' '}{/if}{count} {count === 1 ? 'step' : 'steps'}{#if total}{' '}· {all}{/if} · {cost}
</p>
<h3>Steps</h3>
{#if steps.length}
  {#if steps.length < count}<p class="sub">Reading {count - steps.length} earlier {count - steps.length === 1 ? 'step' : 'steps'}</p>{/if}
  <ul class="tl">
    {#each steps as s (s.id)}
      <li>
        {#if more(s)}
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
  </ul>
{:else}
  <p class="sub">No steps yet.</p>
{/if}
{#if files.length}
  <h3>Files</h3>
  <ul class="tl">
    {#each files as f (f.path)}
      <li>
        <div class="plain">
          <span class="label">{#if shell.phone}<Icon name="read" />{/if}<span title={f.path}>{f.path.split('/').pop()}</span></span>
          <span class="when">{#if f.added !== undefined}<b class="add">+{f.added}</b>{/if} {#if f.removed !== undefined}<b class="del">-{f.removed}</b>{/if}</span>
        </div>
      </li>
    {/each}
  </ul>
{/if}

<style>
  h3 { font-size: 16px; font-weight: 500; color: var(--l1); margin: 24px 0 8px; }
  li { padding: 12px 0; line-height: 24px; border-bottom: 1px solid var(--line); color: var(--l1); overflow-wrap: anywhere; }
  summary, .plain { display: flex; justify-content: space-between; gap: 16px; }
  summary { cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  .when { color: var(--l3); white-space: nowrap; }
  pre { margin-top: 8px; padding: 8px 12px; background: var(--ground); border-radius: var(--r1); white-space: pre-wrap; max-height: 240px; overflow: auto; }
  a { color: var(--lamp); }
  :global(.lm.phone) li { border: 0; padding: 0 20px; min-height: 48px; display: grid; align-content: center; font-size: 16px; }
  :global(.lm.phone) summary, :global(.lm.phone) .plain { align-items: center; min-height: 48px; }
  :global(.lm.phone) .label { display: flex; gap: 16px; align-items: center; }
  :global(.lm.phone) .label :global(svg.ic) { width: 20px; height: 20px; color: var(--l3); }
  :global(.lm.phone) .when { font-size: 13px; }
  :global(.lm.phone) h3 { padding: 0 20px; font-size: 15px; margin: 16px 0 4px; }
  :global(.lm.phone) p.sub { padding: 0 20px; }
</style>
