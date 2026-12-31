<!-- The frame: the same places on a Mac, a browser and a phone, laid out for each. -->
<script lang="ts" module>
  import type { Component } from 'svelte';
  import type { Client } from './lib/contract';

  /** What a screen built elsewhere (Activity, Analysis, Settings) is given. */
  export type ModuleProps = {
    client: Client;
    phone: boolean;
    openChat(id: string): void;
    toast(text: string, undo?: () => void): void;
  };
  export type Modules = Partial<Record<'activity' | 'analysis' | 'settings', Component<ModuleProps>>>;
</script>

<script lang="ts">
  import './tokens.css';
  import { onMount, untrack } from 'svelte';
  import ChatScreen from './chat/ChatScreen.svelte';
  import Compose from './chat/Compose.svelte';
  import Did from './chat/Did.svelte';
  import PhoneChat from './chat/PhoneChat.svelte';
  import PhoneList from './chat/PhoneList.svelte';
  import Actions from './frame/Actions.svelte';
  import { itemsFor } from './frame/context';
  import Dialog from './frame/Dialog.svelte';
  import Dock from './frame/Dock.svelte';
  import { keyboard } from './frame/keys';
  import Menu from './frame/Menu.svelte';
  import Palette from './frame/Palette.svelte';
  import PhoneNav from './frame/PhoneNav.svelte';
  import Picker from './frame/Picker.svelte';
  import Sheet from './frame/Sheet.svelte';
  import Sizer from './frame/Sizer.svelte';
  import Toast from './frame/Toast.svelte';
  import Home from './home/Home.svelte';
  import PhoneHome from './home/PhoneHome.svelte';
  import { PLACES, type Place, provideShell, Shell } from './lib/shell.svelte';

  let { client, phone, modules = {} }: { client: Client; phone?: boolean; modules?: Modules } = $props();
  const isPhone = untrack(() => phone ?? (client.device().kind === 'android' || matchMedia('(max-width: 699px)').matches));
  const shell = untrack(() => new Shell(client, isPhone));
  provideShell(shell);

  // A place not built yet is not shown; the others keep their Cmd numbers.
  const places = $derived(
    PLACES.map(([id, title], i) => [id, title, i + 1] as [Place, string, number]).filter(
      ([id]) => id === 'home' || id === 'chat' || modules[id as keyof Modules],
    ),
  );
  const Module = $derived(modules[shell.place as keyof Modules]);
  const sheetView = $derived(shell.openId ? shell.store.views[shell.openId] : undefined);
  const sheetRun = $derived(sheetView?.runs.find((r) => r.id === shell.did));
  const toast = (text: string, undo?: () => void) => shell.say(text, undo);

  let app = $state<HTMLDivElement>();
  function measure() {
    if (isPhone) return;
    const m = Math.max(24, Math.min(72, innerWidth * 0.04));
    shell.wide = Math.min(1520, innerWidth - (shell.nav === 'rail' ? 168 : 0) - 2 * m) >= 1240;
  }
  $effect(() => {
    void shell.nav;
    measure();
  });

  // A run that ends while its chat is on screen has been read.
  let unread = new Set<string>();
  $effect(() => {
    const row = shell.chat;
    if (!row?.unread) {
      if (row) unread.delete(row.id);
      return;
    }
    if (shell.place === 'chat' && !shell.away && !unread.has(row.id)) {
      unread.add(row.id);
      untrack(() => void shell.run('read', { chat: row.id, on: true }));
    }
  });

  // Where the keyboard starts on each page.
  $effect(() => {
    const place = shell.place;
    void shell.openId;
    if (isPhone) return;
    queueMicrotask(() => {
      if (shell.ask || shell.palette) return;
      const at = place === 'home' ? '[data-find]' : place === 'chat' ? 'textarea[aria-label=Message]' : '';
      if (at) app?.querySelector<HTMLElement>(at)?.focus({ preventScroll: true });
    });
  });

  function context(e: MouseEvent) {
    const found = itemsFor(shell, e.target as Element);
    if (!found) return;
    e.preventDefault();
    shell.show(found.items, e.clientX, e.clientY, found.title);
  }
  function menuKey(e: KeyboardEvent) {
    if (!(e.shiftKey && e.key === 'F10') && e.key !== 'ContextMenu') return;
    const at = document.querySelector('.row.sel') ?? (e.target as Element);
    const found = itemsFor(shell, at);
    if (!found) return;
    e.preventDefault();
    const r = at.getBoundingClientRect();
    shell.show(found.items, r.left + 24, r.top + r.height / 2, found.title);
  }

  onMount(() => {
    const work = shell.store.start();
    // The phone's keyboard shrinks what is visible; the frame follows it.
    const fit = () => app?.style.setProperty('--vh', `${window.visualViewport!.height}px`);
    if (isPhone) window.visualViewport?.addEventListener('resize', fit);
    const off = isPhone ? undefined : keyboard(shell, () => places);
    // The width of a thin scrollbar, so that columns that scroll keep the same text edge.
    const probe = document.body.appendChild(document.createElement('div'));
    probe.style.cssText = 'position:absolute;width:99px;overflow:scroll;scrollbar-width:thin';
    document.documentElement.style.setProperty('--sb', `${probe.offsetWidth - probe.clientWidth}px`);
    probe.remove();
    return () => {
      work.stop();
      off?.();
      window.visualViewport?.removeEventListener('resize', fit);
    };
  });
</script>

<svelte:window onresize={measure} onkeydown={menuKey} />

<div
  bind:this={app}
  class="lm"
  class:mac={!isPhone}
  class:phone={isPhone}
  class:rail={!isPhone && shell.nav === 'rail'}
  class:wide={shell.wide}
  class:nolist={shell.nolist}
  class:inchat={isPhone && shell.place === 'chat' && !!shell.openId}
  oncontextmenu={context}
  role="presentation"
>
  {#if !isPhone}
    <Dock {places} />
    <div class="stage">
      {#if shell.place === 'home'}
        <div class="screen"><Home /></div>
      {:else if shell.place === 'chat'}
        <div class="screen"><ChatScreen /></div>
      {:else if Module}
        <div class="screen"><Module {client} phone={false} openChat={(id) => shell.open(id)} {toast} /></div>
      {/if}
      {#if shell.place === 'chat' || (Module && shell.place !== 'analysis')}<Sizer />{/if}
    </div>
    <Picker />
    <Palette {places} />
    <Menu />
  {:else}
    {#if shell.place === 'home' || (shell.from === 'home' && (shell.composing || shell.openId))}
      <PhoneHome />
    {:else if shell.place === 'chat'}
      <PhoneList />
    {:else if Module}
      <main class="mod"><Module {client} phone={true} openChat={(id) => shell.open(id)} {toast} /></main>
    {/if}
    <PhoneNav {places} />
    {#if shell.place === 'chat' && shell.openId}
      {#key shell.openId}<PhoneChat id={shell.openId} />{/key}
    {:else if shell.composing}
      <Compose />
    {/if}
    <Actions />
  {/if}
  {#if shell.didSheet && sheetRun}
    <Sheet title="What it did" onclose={() => (shell.didSheet = false)}>
      <Did run={sheetRun} steps={sheetView!.steps.filter((s) => s.run === sheetRun.id)} total />
    </Sheet>
  {/if}
  <Dialog />
  <Toast />
</div>

<style>
  .lm { height: 100%; }
  .mac { display: grid; grid-template: 'stage' minmax(0, 1fr) 'nav' 72px / minmax(0, 1fr); }
  .mac.rail { grid-template: 'nav stage' minmax(0, 1fr) / 168px minmax(0, 1fr); }
  .stage { grid-area: stage; position: relative; }
  .screen { position: absolute; inset: 0; animation: lm-in 160ms ease-out; }
  .phone { position: fixed; left: 0; right: 0; top: 0; height: var(--vh, 100dvh); overflow: hidden; }
  .mod { position: absolute; inset: 0 0 calc(80px + env(safe-area-inset-bottom)); overflow: hidden; padding-top: env(safe-area-inset-top); }
</style>
