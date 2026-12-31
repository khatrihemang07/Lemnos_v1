<!-- The phone's open chat, over the screen it came from. -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { busy } from '../lib/actions';
  import Icon from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { clock, headerState } from '../lib/words';
  import { grow } from './grow';
  import Talk from './Talk.svelte';

  let { id }: { id: string } = $props();
  const shell = useShell();
  const chat = $derived(shell.store.row(id));
  const who = $derived(shell.who('chat'));
  const text = $derived(shell.store.drafts[id] ?? '');
  const running = $derived(!!chat && busy(chat));
  const stopping = $derived(running && !text.trim());
  let end = $state(true);
  let talk = $state<Talk>();
  let box = $state<HTMLTextAreaElement>();

  $effect(() => {
    const close = () => {
      if (shell.place === 'chat' && shell.openId) {
        shell.openId = null;
        shell.place = shell.from;
      }
    };
    const drop = untrack(() => shell.back.push(close));
    return () => untrack(drop);
  });
  $effect(() => {
    void text;
    if (box) grow(box, '48px');
  });
  function typed(e: Event) {
    const area = e.currentTarget as HTMLTextAreaElement;
    const at = /(^|\s)@$/.test(area.value);
    if (at) area.value = area.value.slice(0, -1);
    const value = area.value;
    shell.store.draft(id, value);
    if (at) {
      box?.blur();
      shell.pickProfile('chat', box!);
    }
  }
  async function press() {
    if (stopping) return void shell.stop(id);
    if (await shell.send('chat', text)) {
      shell.store.draft(id, '');
      talk?.latest();
    }
  }
  const back = () => {
    shell.openId = null;
    shell.place = shell.from;
  };
</script>

<section class="page" aria-label="Chat">
  <header class="head">
    <button class="icon" aria-label="Back" onclick={back}><Icon name="back" /></button>
    <span class="txt" data-head={id}><b>{chat?.title ?? ''}</b><span>{chat ? (shell.away ? 'Mac is away, read only' : headerState(chat)) : ''}</span></span>
    <button class="icon" aria-label="More actions" onclick={() => chat && shell.show(shell.items(chat, true), 0, 0, chat.title)}><Icon name="more" /></button>
  </header>
  <Talk bind:this={talk} {id} bind:end />
  <div class="foot">
    {#if !end}<button class="btn latest" onclick={() => talk?.latest()}>Latest</button>{/if}
    {#if shell.away && shell.store.device.savedAt}<p class="saved">Saved {clock(shell.store.device.savedAt)}</p>{/if}
    <div class="box">
      <textarea bind:this={box} rows="1" aria-label="Message" value={text} disabled={shell.away} placeholder={shell.away ? 'Your Mac is away' : running ? 'Write the next message' : 'Message'} oninput={typed}></textarea>
      <button class="send" disabled={shell.away || (!stopping && !text.trim())} aria-label={stopping ? 'Stop' : 'Send'} onpointerdown={(e) => e.preventDefault()} onclick={press}>
        {#if stopping}<i></i>{:else}<Icon name="send" />{/if}
      </button>
    </div>
    <button class="ainame" data-who="chat" disabled={shell.away} onclick={(e) => shell.pickProfile('chat', e.currentTarget)}>{who.name}, {who.model}</button>
  </div>
</section>

<style>
  .page { position: absolute; inset: 0; z-index: 10; display: flex; flex-direction: column; background: var(--ground); animation: push 260ms cubic-bezier(.2, .85, .25, 1); }
  @keyframes push { from { transform: translateX(102%); } }
  .head { display: flex; align-items: center; gap: 8px; height: calc(64px + env(safe-area-inset-top)); flex: none; padding: env(safe-area-inset-top) 8px 0; }
  .txt { flex: 1; display: block; }
  .txt b, .txt span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .txt b { font-size: 20px; line-height: 26px; font-weight: 600; color: var(--l1); }
  .txt span { font-size: 13px; line-height: 18px; color: var(--l3); }
  .foot { position: relative; background: var(--plane); padding: 8px 20px calc(8px + env(safe-area-inset-bottom)); }
  :global(.lm.phone) .latest { position: absolute; left: 50%; transform: translateX(-50%); top: -56px; background: var(--raised); z-index: 2; }
  .saved { font-size: 13px; color: var(--l3); padding-bottom: 8px; }
  .box { display: flex; align-items: flex-end; gap: 8px; }
  textarea { flex: 1; display: block; resize: none; height: 48px; max-height: 144px; padding: 12px 16px; border-radius: 24px; background: var(--ground); box-shadow: inset 0 0 0 1px var(--edge); font-size: 16px; line-height: 24px; color: var(--l1); }
  .send { width: 48px; height: 48px; border-radius: 24px; display: grid; place-items: center; background: var(--lamp); color: var(--lamp-ink); flex: none; }
  .send i { width: 16px; height: 16px; border-radius: 3px; background: currentColor; }
  .ainame { font-size: 14px; color: var(--l3); min-height: 48px; padding: 0 12px; border-radius: 24px; display: flex; align-items: center; max-width: 100%; }
</style>
