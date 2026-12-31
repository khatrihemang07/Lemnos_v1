<!-- The phone's open chat, over the screen it came from. -->
<script lang="ts">
  import { keeps } from '../lib/contract';
  import { overlay } from '../lib/overlay';
  import { modelName } from '../lib/models';
  import { busy, canClose, takes } from '../lib/actions';
  import Icon from '../frame/Icon.svelte';
  import Skills from '../frame/Skills.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { clean, clock, headerState } from '../lib/words';
  import { grow } from './grow';
  import Talk from './Talk.svelte';
  import Unsent from './Unsent.svelte';

  let { id }: { id: string } = $props();
  const shell = useShell();
  const chat = $derived(shell.store.row(id));
  const who = $derived(shell.who('chat'));
  const text = $derived(shell.store.drafts[id] ?? '');
  const running = $derived(!!chat && busy(chat));
  const closable = $derived(!!chat && canClose(chat) && !shell.away);
  const stopping = $derived(!shell.away && running && !text.trim());
  const gone = $derived(!shell.away && shell.gone);
  const heir = $derived(gone && chat && !running ? shell.heir(chat) : undefined);
  let talk = $state<Talk>();
  let box = $state<HTMLTextAreaElement>();

  $effect(() => {
    void text;
    if (box) grow(box, '48px');
  });
  function typed(e: Event) {
    const area = e.currentTarget as HTMLTextAreaElement;
    const at = /(^|\s)@$/.test(area.value);
    if (at) area.value = area.value.slice(0, -1);
    const value = clean(area.value);
    if (value !== area.value) area.value = value;
    shell.store.draft(id, value);
    if (at) {
      box?.blur();
      shell.pickProfile('chat', box!);
    }
  }
  async function press() {
    if (stopping) return void shell.stop(id);
    talk?.latest();
    await shell.send('chat', text);
    talk?.latest();
  }
  const back = () => {
    shell.openId = null;
    shell.place = shell.from;
  };
</script>

<section class="page" aria-label="Chat" use:overlay>
  <header class="head">
    <button class="icon" aria-label="Back" onclick={back}><Icon name="back" /></button>
    <svelte:element this={closable ? 'button' : 'span'} class="txt" data-head={id} onclick={() => closable && chat && shell.openInfo(chat)} role={closable ? 'button' : undefined}><b>{chat?.title ?? ''}</b><span class:asks={!!chat?.asks}>{chat ? (shell.away ? 'Mac is away, read only' : headerState(chat, shell.away)) : ''}{closable ? ' · Open' : ''}</span></svelte:element>
    <button class="icon" aria-label="More actions" onclick={() => chat && shell.show(shell.items(chat, true), 0, 0, chat.title)}><Icon name="more" /></button>
  </header>
  <Talk bind:this={talk} {id} />
  <div class="foot">
    {#if shell.away && shell.store.device.savedAt}<p class="saved">{keeps(shell.store.device) ? 'Saved' : 'Last read'} {clock(shell.store.device.savedAt)}</p>{/if}
    <Unsent box={id} />
    {#if gone}
      <div class="gone"><span>Its AI was removed.</span>{#if heir}<button class="btn" onclick={() => shell.give(id)}>Give it to {heir.name}</button>{/if}</div>
    {/if}
    <div class="box">
      <textarea bind:this={box} rows="1" aria-label="Message" value={text} disabled={shell.away} placeholder={shell.away ? 'Your Mac is away' : running && !(chat && takes(chat)) ? 'Next message' : 'Message'} oninput={typed}></textarea>
      <Skills where="chat" {box} {text} onpick={(t) => shell.store.draft(id, t)} />
      <button class="ainame" data-who="chat" aria-label="{who.name}, {modelName(who.model)}" disabled={shell.away} onclick={(e) => shell.pickProfile('chat', e.currentTarget)}><span>{who.name}</span><small>{modelName(who.model)}</small></button>
      <button class="send" disabled={shell.away || (gone && !stopping)} aria-label={stopping ? 'Stop' : 'Send'} onpointerdown={(e) => e.preventDefault()} onclick={press}>
        {#if stopping}<i></i>{:else}<Icon name="send" />{/if}
      </button>
    </div>
  </div>
</section>

<style>
  .page { position: absolute; inset: 0; z-index: 10; display: flex; flex-direction: column; background: var(--ground); animation: push 260ms cubic-bezier(.2, .85, .25, 1); }
  @keyframes push { from { transform: translateX(102%); } }
  .head { display: flex; align-items: center; gap: 8px; height: calc(64px + var(--safe-top)); flex: none; padding: var(--safe-top) 8px 0; }
  .txt { flex: 1; display: block; }
  button.txt { min-height: 48px; text-align: left; }
  .txt b, .txt span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .txt span.asks { color: var(--need); }
  .txt b { font-size: 20px; line-height: 1.3; font-weight: 600; color: var(--l1); }
  .txt span { font-size: 13px; line-height: 1.385; color: var(--l3); }
  .foot { position: relative; background: var(--plane); padding: 8px 20px calc(8px + var(--safe-bottom) + var(--toast, 0px)); }
  .gone { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; padding-bottom: 8px; font-size: 14px; color: var(--l2); }
  .saved { font-size: 13px; color: var(--l3); padding-bottom: 8px; }
  .box { display: flex; align-items: flex-end; border-radius: 24px; background: var(--ground); box-shadow: inset 0 0 0 1px var(--edge); }
  /* That the AI has not got a skill is said on a line of its own, above the box's. */
  .box { flex-wrap: wrap; }
  .box:focus-within { box-shadow: inset 0 0 0 1px var(--lamp); }
  textarea:focus-visible { outline: 0; }
  .box :global(.missing) { order: -1; flex: 0 0 100%; margin: 0; padding: 12px 8px 4px 16px; }
  textarea { flex: 1; display: block; resize: none; height: 48px; max-height: 144px; padding: calc((48px - 1.5rem) / 2) 8px calc((48px - 1.5rem) / 2) 16px; font-size: 16px; line-height: 24px; color: var(--l1); }
  .ainame { flex: none; max-width: 112px; height: 48px; padding: 0 8px; display: flex; flex-direction: column; justify-content: center; align-items: flex-end; font-size: 13px; line-height: 16px; color: var(--l3); }
  .ainame span, .ainame small { max-width: 100%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .ainame small { font-size: 12px; color: var(--l4); }
  .send { width: 48px; height: 48px; border-radius: 24px; display: grid; place-items: center; background: var(--lamp); color: var(--lamp-ink); flex: none; }
  .send i { width: 16px; height: 16px; border-radius: 3px; background: currentColor; }
</style>
