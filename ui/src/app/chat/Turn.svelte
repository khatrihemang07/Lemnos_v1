<!-- One turn: your words in a row, or the work, the answer, its files and what is next. -->
<script lang="ts">
  import { findLast } from '../lib/last';
  import { busy, canCarryOn, taker } from '../lib/actions';
  import type { ChatRow, RunRow } from '../lib/contract';
  import type { Turn } from '../lib/conversation';
  import { modelName } from '../lib/models';
  import { useShell } from '../lib/shell.svelte';
  import { clock, profileName, status } from '../lib/words';
  import Files from './Files.svelte';
  import Markdown from './Markdown.svelte';
  import Said from './Said.svelte';
  import Work from './Work.svelte';

  let { turn, chat, tail, answer, held = false }: { turn: Turn; chat: ChatRow; tail: boolean; /** The run that answered what you said here. */ answer?: RunRow; /** A message below still waits, with its own Carry on. */ held?: boolean } = $props();
  const shell = useShell();
  const run = $derived(turn.run);
  /** Something is already on its way here: no second button for it. */
  const asked = $derived([...shell.store.outbox.list, ...shell.store.outbox.sent].some((e) => e.input.chat === chat.id));
  // The run at work holds it and its harness has not started: the header's "Working" says it all.
  const starting = $derived(chat.state === 'working' && !!turn.message?.run);
  const live = $derived(!shell.away && run?.outcome === 'working' && chat.state === 'working');
  /** Said in the middle of the run that is at work, and given to its tool. */
  const given = $derived(chat.state === 'working' && !!answer && turn.message?.run === answer.id && answer.outcome === 'working' && turn.message.at > answer.began);
  // What was asked and answered stands by itself, one quiet line each.
  const asks = $derived(turn.steps.filter((s) => s.key.startsWith('ask:')));
  const work = $derived(turn.steps.filter((s) => !s.key.startsWith('ask:')));
  // Before a message and after it are one run: the step still at work may stand above.
  const above = $derived(!turn.part && !work.some((s) => s.state === 'working') && !!shell.store.views[chat.id]?.steps.some((s) => s.run === run?.id && s.state === 'working'));
  const meta = $derived.by(() => {
    const at = turn.message ? clock(turn.message.at) : '';
    if (!answer) return at;
    const account = profileName(shell.store.profiles, answer.profile, answer.harness);
    return `${account}${answer.model ? ` ${modelName(answer.model)}` : ''} · ${at}`;
  });
  const stuck = $derived(tail && (chat.state === 'limited' || chat.state === 'waiting'));
  const reason = $derived((tail ? chat.reason : undefined) ?? (run?.outcome === 'working' ? undefined : run?.reason));
  const bad = $derived(run?.outcome === 'failed' || run?.outcome === 'limited' || run?.outcome === 'interrupted' || (tail && (chat.state === 'failed' || chat.state === 'limited')));
  const to = $derived(taker(chat, shell.store.profiles));
</script>

{#snippet rest(message: string)}
  <button class="btn whole" onclick={() => shell.store.wholeMessage(chat.id, message)}>Show the whole message</button>
{/snippet}

{#if turn.message?.from === 'user'}
  <Said text={turn.message.text} turn={turn.key} {meta} />
  {#if turn.message.cut}{@render rest(turn.message.id)}{/if}
  {#if turn.message.state === 'sent' && given}
    <p class="queued">Sent, it will see this at its next step</p>
  {:else if turn.message.state === 'sent' && !starting}
    <p class="queued">
      {#if chat.state === 'queued'}{status(chat, shell.away).text}{:else if chat.state === 'working'}Waits until this is done{:else}Waiting: not taken up yet{/if}
      {#if !busy(chat) && !shell.away && !asked}<button class="btn" onclick={() => shell.run('carryOn', { chat: chat.id })}>Carry on</button>{/if}
    </p>
  {/if}
{:else}
  <div class="ai" data-turn={turn.key}>
    {#if turn.why}<p class="woke">{turn.why}</p>{/if}
    {#if run && !above}<Work run={{ ...run, steps: run.steps - asks.length }} steps={work} {chat} {live} part={turn.part || !!chat.asks} />{/if}
    {#each asks as s (s.id)}<p class="answered">{s.label}</p>{/each}
    {#if turn.message?.text}<Markdown text={turn.message.text} writing={live} />{/if}
    {#if turn.message?.cut}{@render rest(turn.message.id)}{/if}
    {#if reason}
      <p class="why" class:bad>{reason}{#if tail && chat.state === 'waiting' && chat.resetsAt}{' '}It will try again at {clock(chat.resetsAt)}.{/if}</p>
    {/if}
    {#if turn.files.length}<Files files={turn.files} />{/if}
    {#if tail && !shell.away && !asked}
      {#if stuck}
        <div class="acts">
          {#if to}<button class="btn main" onclick={() => shell.give(chat.id)}>Give it to {to.name}</button>{/if}
          {#if chat.state === 'waiting'}
            <button class="btn" onclick={() => shell.wait(chat.id)}>{chat.resetsAt ? `Cancel the ${clock(chat.resetsAt)} try` : 'Cancel the wait'}</button>
          {:else if chat.resetsAt}
            <button class="btn" onclick={() => shell.wait(chat.id)}>Try at {clock(chat.resetsAt)}</button>
          {/if}
        </div>
      {:else if canCarryOn(chat) && !held}
        <div class="acts"><button class="btn main" onclick={() => shell.run('carryOn', { chat: chat.id })}>Carry on</button></div>
      {/if}
    {/if}
  </div>
{/if}

<style>
  .queued { display: flex; align-items: center; gap: 12px; margin-top: -16px; font-size: 13px; color: var(--l3); }
  .woke { margin-bottom: 8px; font-size: 13px; line-height: 20px; color: var(--l3); overflow-wrap: anywhere; }
  .whole { align-self: flex-start; }
  .answered { margin-bottom: 8px; font-size: 14px; line-height: 20px; color: var(--l3); }
  .ai { color: var(--l2); }
  .why { margin-top: 16px; color: var(--l1); max-width: 70ch; }
  .why.bad { color: var(--need); }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
  .why + .acts { margin-top: 8px; }
  :global(.lm.phone) .ai { margin: 16px 0; color: var(--l1); overflow-wrap: anywhere; }
  :global(.lm.phone) .queued { margin: -12px 0 0; }
  :global(.lm.phone) .why { font-size: 14px; margin-top: 8px; }
</style>
