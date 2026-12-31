<!-- A question from the AI, at the end of the conversation. The work waits for the answer. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import type { ChatRow } from '../lib/contract';
  import { useShell } from '../lib/shell.svelte';

  let { chat, asks }: { chat: ChatRow; asks: NonNullable<ChatRow['asks']> } = $props();
  const shell = useShell();
  /** The labels chosen and the own words, for each question. Kept by the shell, so that they are
      still there after another chat or layout. */
  const key = untrack(() => `${chat.id} ${asks.id}`);
  const fresh = $state(untrack(() => ({ picks: asks.questions.map((): string[] => []), words: asks.questions.map(() => '') })));
  const draft = shell.asking.get(key) ?? fresh;
  shell.asking.set(key, draft);
  let sending = $state(false);
  const answers = $derived(draft.picks.map((p, i) => (draft.words[i]?.trim() ? [...p, draft.words[i]!.trim()] : p)));
  const ready = $derived(answers.every((a) => a.length) && !shell.away && !sending);
  /** The question the number keys choose in: a single choice moves on to the next. */
  let current = $state(0);

  function choose(i: number, label: string) {
    if (shell.away || sending) return;
    if (asks.questions[i]!.multi) {
      current = i;
      draft.picks[i] = draft.picks[i]!.includes(label) ? draft.picks[i]!.filter((x) => x !== label) : [...draft.picks[i]!, label];
    } else {
      draft.picks[i] = [label];
      draft.words[i] = '';
      current = Math.min(i + 1, asks.questions.length - 1);
    }
  }
  function own(i: number, text: string) {
    draft.words[i] = text;
    if (!asks.questions[i]!.multi && text.trim()) draft.picks[i] = [];
  }
  async function answer() {
    if (!ready) return;
    sending = true;
    const id = asks.id;
    shell.answered.add(id);
    if (!(await shell.run('answer', { chat: chat.id, id, answers: $state.snapshot(answers) }))) {
      shell.answered.delete(id);
      sending = false;
    } else shell.asking.delete(key);
  }
  function keys(e: KeyboardEvent) {
    if (shell.phone || e.metaKey || e.ctrlKey || e.altKey || e.isComposing) return;
    if (shell.menu || shell.picker || shell.ask || shell.palette || shell.skills || shell.didSheet) return;
    const t = e.target as HTMLElement;
    const own = !!t.closest?.('.question input');
    // The message box keeps its keys once something is written in it.
    const writing = t instanceof HTMLInputElement || (t instanceof HTMLTextAreaElement && (t.value !== '' || t.getAttribute('aria-label') !== 'Message'));
    const n = /^(?:Digit|Numpad)([1-9])$/.exec(e.code)?.[1];
    if (n && !writing) {
      const option = asks.questions[current]?.options[+n - 1];
      if (!option) return;
      e.preventDefault();
      choose(current, option.label);
    } else if (e.key === 'Enter' && !e.shiftKey && (own || !writing)) {
      // Another button keeps Return for itself.
      if (t.closest?.('button, a, summary') && !t.closest('.question .option')) return;
      if (!ready) return;
      e.preventDefault();
      void answer();
    }
  }
  // Gone without this device's answer: said where it was answered elsewhere.
  const askId = $derived(asks.id);
  const chatId = $derived(chat.id);
  $effect(() => {
    const id = askId;
    const at = chatId;
    return () =>
      // Once everything has been read, not only the list.
      void Promise.resolve().then(() => shell.store.refresh()).then(() => {
        if (shell.store.row(at)?.asks?.id === id) return;
        shell.asking.delete(`${at} ${id}`);
        if (shell.answered.has(id)) return;
        // Stopped or withdrawn leaves the same steps, saying it was not answered.
        const steps = shell.store.views[at]?.steps ?? [];
        if (shell.store.row(at)?.state === 'working' && steps.some((s) => s.key.startsWith(`ask:${id}:`) && !s.label.endsWith(' Not answered')))
          shell.say('Answered on another device.');
      });
  });
</script>

<svelte:window onkeydowncapture={keys} />

<div class="question">
  {#each asks.questions as q, i (i)}
    <div class="q" role="group" aria-label={q.question} onfocusin={() => (current = i)}>
      {#if q.header}<p class="header">{q.header}</p>{/if}
      <p class="asked">{q.question}</p>
      {#if q.multi}<p class="header">Choose one or more</p>{/if}
      <div role={q.multi ? undefined : 'radiogroup'} aria-label={q.multi ? undefined : q.question}>
        {#each q.options as o, j (o.label)}
          <button class="option" role={q.multi ? 'checkbox' : 'radio'} aria-checked={draft.picks[i]!.includes(o.label)} disabled={shell.away || sending} onclick={() => choose(i, o.label)}>
            <i class="mark" class:multi={q.multi}></i>
            <span class="words"><span>{o.label}</span>{#if o.description}<small>{o.description}</small>{/if}</span>
            {#if !shell.phone && i === current && j < 9}<span class="k" aria-hidden="true">{j + 1}</span>{/if}
          </button>
        {/each}
      </div>
      <input class="own" aria-label="Answer in your own words" placeholder="Or answer in your own words" autocorrect={shell.phone ? undefined : 'off'} autocapitalize={shell.phone ? undefined : 'off'} value={draft.words[i]} disabled={shell.away || sending} oninput={(e) => own(i, e.currentTarget.value)} />
    </div>
  {/each}
  <div class="end">
    <button class="btn main" disabled={!ready} onclick={answer}>Answer{#if !shell.phone} <span class="k">Return</span>{/if}</button>
    <span class="note" role="status">{shell.away ? 'Your Mac is away, so you cannot answer here.' : sending ? 'Sending your answer' : ''}</span>
  </div>
</div>

<style>
  .question { display: flex; flex-direction: column; gap: 24px; }
  .header { font-size: 13px; line-height: 20px; color: var(--l4); }
  .asked { color: var(--l1); margin-bottom: 4px; }
  /* The highlight grows outwards, so that the words keep the answer's left edge. A field has its
     border at the message box's edges. */
  .option, .own { display: flex; padding: 8px 12px; border-radius: var(--r1); }
  .own { width: 100%; }
  .option { width: calc(100% + 24px); margin: 0 -12px; position: relative; align-items: flex-start; gap: 12px; min-height: 40px; line-height: 24px; color: var(--l2); }
  @media (hover: hover) and (pointer: fine) { .option:not(:disabled):hover { background: var(--plane); } }
  .option[aria-checked='true'] { background: var(--lit); color: var(--l1); }
  .mark { flex: none; width: 16px; height: 16px; margin-top: 4px; border-radius: 50%; box-shadow: inset 0 0 0 1.5px var(--l4); }
  .mark.multi { border-radius: 4px; }
  [aria-checked='true'] .mark { background: var(--lamp); box-shadow: inset 0 0 0 1.5px var(--lamp), inset 0 0 0 4px var(--lit); }
  .words { flex: 1; }
  small { display: block; font-size: 14px; line-height: 20px; color: var(--l3); }
  .option > .k { flex: none; align-self: center; }
  :global(.lm) .question .option > :global(.k) { display: inline-block; }
  .own { margin-top: 4px; min-height: 40px; font-size: 16px; color: var(--l1); background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); outline: 0; }
  .own:focus { box-shadow: inset 0 0 0 1px var(--lamp); }
  .own::placeholder { color: var(--l4); }
  .end { display: flex; align-items: center; gap: 12px; }
  .note { font-size: 13px; color: var(--l3); }
  :global(.lm.phone) .question { margin: 16px 0; }
  :global(.lm.phone) .q + .q, :global(.lm.phone) .end { margin-top: 24px; }
  :global(.lm.phone) .question { display: block; }
  :global(.lm.phone) .option, :global(.lm.phone) .own { min-height: 48px; }
  :global(.lm.phone) .option { padding: 12px; }
  :global(.lm.phone) .end { flex-wrap: wrap; }
  :global(.lm.phone) .end .btn { min-height: 48px; }
</style>
