<!-- One turn: your words in a bubble, or the answer with its live steps, files and what is next. -->
<script lang="ts">
  import { findLast } from '../lib/last';
  import { busy, canCarryOn, taker } from '../lib/actions';
  import type { ChatRow, Step } from '../lib/contract';
  import { isShort, liveStep, type Turn } from '../lib/conversation';
  import { useShell } from '../lib/shell.svelte';
  import { clock, counting, duration, status, steps } from '../lib/words';
  import Files from './Files.svelte';
  import Markdown from './Markdown.svelte';

  let { turn, chat, tail, column, beside, held = false }: { turn: Turn; chat: ChatRow; tail: boolean; column: boolean; beside?: string; /** A message below still waits, with its own Carry on. */ held?: boolean } = $props();
  const shell = useShell();
  const run = $derived(turn.run);
  /** Something is already on its way here: no second button for it. */
  const asked = $derived([...shell.store.outbox.list, ...shell.store.outbox.sent].some((e) => e.input.chat === chat.id));
  // The run at work holds it and its harness has not started: the header's "Working" says it all.
  const starting = $derived(chat.state === 'working' && !!turn.message?.run);
  const live = $derived(!shell.away && run?.outcome === 'working' && chat.state === 'working');
  const running = $derived(liveStep(turn.steps));
  const now = $derived(running?.step);
  const before = $derived(turn.steps.filter((s) => s.state !== 'working').slice(-2));
  const took = (s: Step) => (s.ended ? duration(s.ended - s.began) : counting(shell.store.now - s.began));
  const stuck = $derived(tail && (chat.state === 'limited' || chat.state === 'waiting'));
  const reason = $derived((tail ? chat.reason : undefined) ?? (run?.outcome === 'working' ? undefined : run?.reason));
  const bad = $derived(run?.outcome === 'failed' || run?.outcome === 'limited' || run?.outcome === 'interrupted' || (tail && (chat.state === 'failed' || chat.state === 'limited')));
  const to = $derived(taker(chat, shell.store.profiles));
  // Its steps already stand in the column beside the chat.
  const inColumn = $derived(!!beside && beside === run?.id);
  const count = $derived(Math.max(turn.steps.length, run?.steps ?? 0));
  function showDid() {
    shell.did = run!.id;
    if (!column) {
      shell.didSheet = true;
    } else if (shell.nodid) shell.toggleDid();
  }
</script>

{#snippet rest(message: string)}
  <button class="btn whole" onclick={() => shell.store.wholeMessage(chat.id, message)}>Show the whole message</button>
{/snippet}

{#if turn.message?.from === 'user'}
  <div class="you" data-turn={turn.key}>{turn.message.text}</div>
  {#if turn.message.cut}{@render rest(turn.message.id)}{/if}
  {#if turn.message.state === 'sent' && !starting}
    <p class="queued">
      {#if chat.state === 'queued'}{status(chat, shell.away).text}{:else if chat.state === 'working'}Waiting to be taken up{:else}Waiting: not taken up yet{/if}
      {#if !busy(chat) && !shell.away && !asked}<button class="btn" onclick={() => shell.run('carryOn', { chat: chat.id })}>Carry on</button>{/if}
    </p>
  {/if}
{:else}
  <div class="ai" class:short={isShort(turn)} data-turn={turn.key}>
    {#if live && !shell.phone}
      <ul class="live">
        {#each before as s (s.id)}<li><span>{s.label}</span><span>{took(s)}</span></li>{/each}
        {#if now}<li class="cur"><span>{running!.label}</span><span>{took(now)}</span></li>{:else}<li class="cur"><span>{chat.step ?? 'Working'}</span><span></span></li>{/if}
      </ul>
    {/if}
    {#if turn.message?.text}<Markdown text={turn.message.text} />{/if}
    {#if turn.message?.cut}{@render rest(turn.message.id)}{/if}
    {#if live && shell.phone}
      <div class="liveb">
        <b>{running?.label ?? chat.step ?? 'Working'}</b>
        <small>{#if now}{took(now)} on this step,{' '}{/if}{counting(shell.store.now - run!.began)} in all</small>
        <div class="segs" role="img" aria-label="{steps(before.length)} done">
          {#each { length: Math.min(10, count) } as _, i (i)}<i></i>{/each}
        </div>
      </div>
    {/if}
    {#if reason}
      <p class="why" class:bad>{reason}{#if tail && chat.state === 'waiting' && chat.resetsAt}{' '}It will try again at {clock(chat.resetsAt)}.{/if}</p>
    {/if}
    {#if turn.files.length}<Files files={turn.files} />{/if}
    {#if count && (!live || shell.phone) && !inColumn}
      <div class="chips">
        <button class={shell.phone ? 'did' : 'btn'} onclick={showDid}>See what it did{#if shell.phone}{' '}({count} {count === 1 ? 'step' : 'steps'}){/if}</button>
      </div>
    {/if}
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
  .you { align-self: flex-end; max-width: min(80%, 70ch); background: var(--lit); color: var(--l1); border-radius: var(--r3); padding: 8px 16px; box-shadow: var(--shadow); white-space: pre-wrap; }
  .queued { align-self: flex-end; display: flex; align-items: center; gap: 12px; margin-top: -16px; font-size: 13px; color: var(--l3); }
  .whole { align-self: flex-start; }
  .ai { color: var(--l2); }
  .short { align-self: flex-start; max-width: min(80%, 70ch); margin-left: -12px; background: var(--plane); border-radius: var(--r3); padding: 8px 12px; color: var(--l1); }
  .live { font-size: 14px; }
  .live li { display: flex; justify-content: space-between; gap: 16px; color: var(--l3); line-height: 32px; }
  .live li span:last-child { white-space: nowrap; }
  .live li span:first-child { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-left: -12px; padding-left: 12px; position: relative; }
  .live li span:first-child::before { content: ''; position: absolute; left: 0; top: 14px; width: 8px; height: 4px; border-radius: 2px; background: var(--l4); }
  .live li.cur { color: var(--l1); font-weight: 600; }
  .live li.cur span:first-child::before { background: var(--lamp); animation: lm-pulse 1.4s ease-in-out infinite; }
  .why { margin-top: 16px; color: var(--l1); max-width: 70ch; }
  .why.bad { color: var(--need); }
  .chips, .acts { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
  .why + .acts { margin-top: 8px; }
  :global(.lm.phone) .you { align-self: flex-end; max-width: 85%; margin: 16px 0 16px auto; width: fit-content; padding: 10px 16px; border-radius: 20px 20px 4px 20px; box-shadow: inset 0 0 0 1px var(--line); overflow-wrap: anywhere; }
  :global(.lm.phone) .ai { margin: 16px 0; color: var(--l1); overflow-wrap: anywhere; }
  :global(.lm.phone) .short { margin-left: 0; max-width: 100%; background: none; padding: 0; }
  :global(.lm.phone) .queued { margin: -12px 0 0; justify-content: flex-end; }
  :global(.lm.phone) .chips { margin-top: 8px; }
  .liveb { margin-top: 16px; }
  .liveb b { display: block; color: var(--l1); font-weight: 600; }
  .liveb small { font-size: 14px; color: var(--l3); }
  .segs { display: flex; gap: 3px; margin-top: 6px; height: 4px; }
  .segs i { width: 16px; border-radius: 2px; background: var(--lamp); }
  .segs i:last-child { animation: lm-pulse 1.4s ease-in-out infinite; }
  .did { color: var(--lamp); font-weight: 600; font-size: 14px; min-height: 48px; display: flex; align-items: center; }
  :global(.lm.phone) .why { font-size: 14px; margin-top: 8px; }
</style>
