<!-- The work above an answer: every step while it goes on, then one line that opens to them. -->
<script lang="ts">
  import type { ChatRow, RunRow, Step } from '../lib/contract';
  import Icon from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { counting } from '../lib/words';
  import Steps from './Steps.svelte';
  import { summary } from './summary';

  let { run, steps, chat, live, part = false }: { run: RunRow; steps: Step[]; chat: ChatRow; live: boolean; /** More of the run follows, or it waits for you: nothing is said to be going on here. */ part?: boolean } = $props();
  const shell = useShell();
  let open = $state(false);
  const line = $derived(summary(run, steps));
  // The harness's own word for what is between two steps, not one of the steps shown above it again.
  const now = $derived(steps.some((s) => s.label === chat.step) ? undefined : (chat.step ?? undefined));
</script>

{#if live}
  <div class="work">
    <Steps {run} {steps} live inline {now} {part} />
    <!-- On the Mac the message box says how long it has been. -->
    {#if shell.phone && !part}<p class="quiet">{counting(shell.store.now - run.began)} in all</p>{/if}
  </div>
{:else if line.did || line.bad || line.halted}
  <div class="work">
    <button class="line" aria-expanded={open} onclick={() => (open = !open)}>
      <span class="chev" class:open><Icon name="down" /></span><span class="names">{line.did}{#if line.halted}{#if line.did}{' · '}{/if}{line.halted}{/if}{#if line.bad}{#if line.did || line.halted}{' · '}{/if}<b class="del">{line.bad}</b>{/if}</span>{#if line.meta}<span class="meta">{line.meta}</span>{/if}
    </button>
    {#if open}<Steps {run} {steps} inline />{/if}
  </div>
{:else if run.ended && line.meta}
  <p class="work quiet">{line.meta}</p>
{/if}

<style>
  .work { margin-bottom: 8px; }
  .quiet { font-size: 13px; color: var(--l4); }
  .line { display: flex; align-items: center; gap: 8px; max-width: 100%; min-height: 28px; font-size: 14px; line-height: 20px; color: var(--l3); }
  .chev { display: flex; flex: none; transform: rotate(-90deg); transition: transform 160ms ease; }
  .chev.open { transform: none; }
  :global(.lm) .chev :global(svg.ic) { width: 16px; height: 16px; }
  .names { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .names b { font-weight: 600; }
  .meta { flex: none; white-space: nowrap; color: var(--l4); }
  :global(.lm.phone) .line { min-height: 48px; width: 100%; }
  :global(.lm.phone) .names { white-space: normal; }
</style>
