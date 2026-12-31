<!-- What it did: every reported step of one run, then the files. -->
<script lang="ts">
  import type { RunRow, Step } from '../lib/contract';
  import { reported } from '../lib/conversation';
  import Icon, { type IconName } from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { counting, duration, profileName } from '../lib/words';
  import Steps from './Steps.svelte';

  let { run, steps, total = false }: { run?: RunRow; steps: Step[]; total?: boolean } = $props();
  const shell = useShell();
  const files = $derived(reported(steps, run));
  const count = $derived(Math.max(steps.length, run?.steps ?? 0));
  const all = $derived(!run ? '' : run.ended ? duration(run.ended - run.began) : counting(shell.store.now - run.began));
  const cost = $derived(
    run?.usage?.usd === undefined
      ? 'cost not reported'
      : `${run.usage.estimated ? 'about ' : ''}$${run.usage.usd.toFixed(2)}`,
  );
</script>

<div class="didwrap">
<p class="sub">
  {#if total && run}{profileName(shell.store.profiles, run.profile, run.harness)}{' '}·{' '}{/if}{count} {count === 1 ? 'step' : 'steps'}{#if total}{' '}· {all}{/if} · {cost}
</p>
<h3>Steps</h3>
{#if steps.length}
  <Steps {run} {steps} />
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
</div>

<style>
  h3 { font-size: 16px; font-weight: 500; color: var(--l1); margin: 24px 0 8px; }
  li { padding: 12px 0; line-height: 24px; border-bottom: 1px solid var(--line); color: var(--l1); overflow-wrap: anywhere; }
  .plain { display: flex; justify-content: space-between; gap: 16px; }
  .when { color: var(--l3); white-space: nowrap; }
  :global(.lm.phone) .didwrap { --pad: 20px; }
  :global(.lm.phone) li { border: 0; padding: 0 20px; min-height: 48px; display: grid; align-content: center; font-size: 16px; }
  :global(.lm.phone) .plain { align-items: center; min-height: 48px; }
  :global(.lm.phone) .label { display: flex; gap: 16px; align-items: center; }
  :global(.lm.phone) .label :global(svg.ic) { width: 20px; height: 20px; color: var(--l3); }
  :global(.lm.phone) .when { font-size: 13px; }
  :global(.lm.phone) h3 { padding: 0 20px; font-size: 15px; margin: 16px 0 4px; }
  :global(.lm.phone) p.sub { padding: 0 20px; }
</style>
