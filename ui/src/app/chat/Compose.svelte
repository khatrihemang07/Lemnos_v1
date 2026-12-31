<!-- The phone's new chat page. What is typed also finds chats. -->
<script lang="ts">
  import { overlay } from '../lib/overlay';
  import { modelName } from '../lib/models';
  import Icon from '../frame/Icon.svelte';
  import Row from '../home/Row.svelte';
  import Waiting from './Waiting.svelte';
  import Unsent from './Unsent.svelte';
  import { useShell } from '../lib/shell.svelte';
  import { clean, shortFolder } from '../lib/words';
  import Skills from '../frame/Skills.svelte';
  import { EXAMPLES } from './examples';

  const shell = useShell();
  const who = $derived(shell.who('chat'));
  const text = $derived(shell.store.drafts.new ?? '');
  const found = $derived(text.trim() ? shell.store.rows.filter((r) => r.title.toLowerCase().includes(text.trim().toLowerCase())) : []);
  let box = $state<HTMLTextAreaElement>();
  const close = () => {
    if (shell.composing) {
      shell.composing = false;
      shell.place = shell.from;
    }
  };
  $effect(() => {
    box?.focus({ preventScroll: true });
  });
  function typed(e: Event) {
    const area = e.currentTarget as HTMLTextAreaElement;
    const at = /(^|\s)@$/.test(area.value);
    if (at) area.value = area.value.slice(0, -1);
    const value = clean(area.value);
    if (value !== area.value) area.value = value;
    shell.store.draft('new', value);
    if (at) {
      box?.blur();
      shell.pickProfile('chat', box!);
    }
  }
  async function send() {
    await shell.send('chat', text);
  }
</script>

<section class="page" aria-label="New chat" use:overlay>
  <header class="head">
    <button class="icon" aria-label="Close" onclick={close}><Icon name="close" /></button>
    <h2>New chat</h2>
  </header>
  <div class="body">
    <Waiting />
    <textarea bind:this={box} aria-label="Message" placeholder="What should it do?" value={text} oninput={typed}></textarea>
    <div class="chips">
      <button class="chip" data-who="chat" onclick={(e) => shell.pickProfile('chat', e.currentTarget)}>{who.name}, {modelName(who.model)}</button>
      <button class="chip" data-folder onclick={() => shell.show(shell.folderItems(), 0, 0, 'Work folder')}>Folder: {shortFolder(shell.folder)}</button>
    </div>
    <Skills where="chat" {box} {text} onpick={(t) => shell.store.draft('new', t)} />
    {#if found.length}
      <h3>Your chats</h3>
      <div class="found">{#each found as c (c.id)}<Row chat={c} />{/each}</div>
    {:else}
      <h3>Try one of these</h3>
      {#each EXAMPLES as e (e)}
        <button class="ex" onclick={() => shell.example(e)}>{e}</button>
      {/each}
    {/if}
  </div>
  <div class="foot"><Unsent box="new" /><button class="btn main" disabled={shell.away || !text.trim()} onclick={send}>Send</button></div>
</section>

<style>
  .page { position: absolute; inset: 0; z-index: 10; display: flex; flex-direction: column; background: var(--ground); animation: push 260ms cubic-bezier(.2, .85, .25, 1); }
  @keyframes push { from { transform: translateX(102%); } }
  .head { display: flex; align-items: center; gap: 8px; height: calc(64px + var(--safe-top)); flex: none; padding: var(--safe-top) 8px 0; }
  .body { flex: 1; overflow-y: auto; overscroll-behavior: contain; padding: 24px 20px; }
  textarea { display: block; width: 100%; resize: none; min-height: 120px; padding: 16px; border-radius: var(--r3); background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); font-size: 16px; line-height: 24px; color: var(--l1); }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; margin: 12px 0; }
  .chip { min-height: 48px; display: inline-flex; align-items: center; padding: 0 16px; border-radius: 24px; background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); font-size: 14px; color: var(--l1); max-width: 100%; overflow-wrap: anywhere; }
  h3 { font-size: 17px; font-weight: 600; color: var(--l1); padding: 32px 0 12px; }
  .found { margin: 0 -20px; }
  .ex { display: flex; align-items: center; width: 100%; min-height: 56px; padding: 8px 16px; border-radius: var(--r2); background: var(--plane); margin-top: 8px; font-size: 16px; color: var(--l1); }
  .foot { padding: 8px 20px calc(8px + var(--safe-bottom) + var(--toast, 0px)); background: var(--plane); }
  .foot :global(.btn) { width: 100%; font-size: 16px; }
</style>
