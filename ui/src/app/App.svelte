<!-- The frame: the same places on a Mac, a browser and a phone, laid out for each. -->
<script lang="ts">
  import './tokens.css';
  import { onMount, untrack } from 'svelte';
  import Activity from './activity/Activity.svelte';
  import Analysis from './analysis/Analysis.svelte';
  import ChatScreen from './chat/ChatScreen.svelte';
  import Compose from './chat/Compose.svelte';
  import Did from './chat/Did.svelte';
  import PhoneChat from './chat/PhoneChat.svelte';
  import PhoneList from './chat/PhoneList.svelte';
  import Actions from './frame/Actions.svelte';
  import { itemsFor, keepSelection, selectionHolder } from './frame/context';
  import Dialog from './frame/Dialog.svelte';
  import Dock from './frame/Dock.svelte';
  import { keyboard } from './frame/keys';
  import Menu from './frame/Menu.svelte';
  import Palette from './frame/Palette.svelte';
  import PhoneNav from './frame/PhoneNav.svelte';
  import Picker from './frame/Picker.svelte';
  import Sheet from './frame/Sheet.svelte';
  import Sizer from './frame/Sizer.svelte';
  import AwayNote from './states/AwayNote.svelte';
  import Toast from './frame/Toast.svelte';
  import Home from './home/Home.svelte';
  import PhoneHome from './home/PhoneHome.svelte';
  import { carried } from './lib/carry';
  import type { Client } from './lib/contract';
  import { SMALL } from './lib/host';
  import { railFits, tight } from './lib/layout';
  import { localPrefs } from './lib/prefs.svelte';
  import { PLACES, type Place, type Prefs, provideShell, Shell } from './lib/shell.svelte';
  import type { CoreSettings, Engine } from './settings/engine';
  import Settings from './settings/Settings.svelte';

  let {
    client,
    phone,
    engine,
    prefs = localPrefs(),
    onsettings,
    onshell,
  }: {
    client: Client;
    phone?: boolean;
    /** What Settings asks of the engine, and Activity for app and device events. */
    engine?: Engine;
    prefs?: Prefs;
    /** Settings showed a choice the engine has taken. */
    onsettings?: (s: CoreSettings) => void;
    /** Hands out the frame, for the system's Back. */
    onshell?: (shell: Shell) => void;
  } = $props();
  const isPhone = untrack(() => phone ?? (client.device().kind === 'android' || matchMedia(SMALL).matches));
  // The same frame goes on in the other layout, with all that is open and typed.
  const before = carried('frame', (): Shell => shell);
  const kept = untrack(() => (before?.store.client === client ? before : undefined));
  const shell: Shell = untrack(() => kept ?? new Shell(client, isPhone, prefs));
  untrack(() => shell.relayout(isPhone));
  provideShell(shell);
  untrack(() => onshell?.(shell));

  const places = $derived(
    PLACES.map(([id, title], i) => [id, title, i + 1] as [Place, string, number]).filter(
      ([id]) => id !== 'settings' || !!engine,
    ),
  );
  const module = $derived(['activity', 'analysis', 'settings'].includes(shell.place));
  const sheetView = $derived(shell.openId ? shell.store.views[shell.openId] : undefined);
  const sheetRun = $derived(sheetView?.runs.find((r) => r.id === shell.did));
  const toast = (text: string, undo?: () => void) => shell.say(text, undo);
  const openChat = (id: string) => shell.open(id);

  $effect(() => {
    const notice = prefs.notice;
    if (notice) untrack(() => shell.say(notice.text, undefined, notice.long));
  });

  // Settings may say to open on the last chat rather than Home.
  let opened = !!kept;
  $effect(() => {
    if (opened || !shell.store.loaded) return;
    opened = true;
    untrack(() => {
      const last = shell.store.rows[0];
      if (prefs.settings.openFirst === 'lastChat' && last && shell.place === 'home') shell.open(last.id);
    });
  });

  // The Mac app draws its traffic lights over the page.
  const native = untrack(() => !isPhone && client.device().kind === 'mac');
  let app = $state<HTMLDivElement>();
  /** The rail as chosen, unless the window is too small for it: the dock then stands in. */
  let rail = $state(false);
  let narrow = $state(false);
  function measure() {
    if (isPhone) return;
    const m = Math.max(24, Math.min(72, innerWidth * 0.04));
    rail = shell.nav === 'rail' && railFits(innerWidth, prefs.settings.textSize);
    narrow = tight(innerWidth, rail);
    shell.wide = Math.min(1520, innerWidth - (rail ? 168 : 0) - 2 * m) >= 1240;
  }
  $effect(() => {
    void [shell.nav, prefs.settings.textSize];
    measure();
  });

  let visible = $state(document.visibilityState !== 'hidden');

  // A run that ends while its chat is on screen has been read: seen, so not while the page is
  // hidden, and coming back to it counts anew.
  let unread = new Set<string>();
  $effect(() => {
    const row = shell.chat;
    if (!visible) {
      unread.clear();
      return;
    }
    if (!row?.unread) {
      if (row) unread.delete(row.id);
      return;
    }
    if (shell.place === 'chat' && !shell.away && !unread.has(row.id)) {
      unread.add(row.id);
      untrack(() => void shell.run('read', { chat: row.id, on: true }));
    }
  });

  // The app is told which chat can be seen, so that no notice is shown for it.
  // Nothing moves on a page that cannot be seen.
  $effect(() => {
    if (visible) delete document.documentElement.dataset.unseen;
    else document.documentElement.dataset.unseen = '';
  });

  $effect(() => {
    const place = shell.place;
    const chat = visible && place === 'chat' ? shell.openId : null;
    untrack(() => client.notices?.shown(chat));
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
    const at = selectionHolder() ?? document.querySelector('.row.sel') ?? (e.target as Element);
    const found = itemsFor(shell, at);
    if (!found) return;
    e.preventDefault();
    const r = at.getBoundingClientRect();
    shell.show(found.items, r.left + 24, r.top + r.height / 2, found.title);
  }

  /** A tapped notice says where to be, so the last chat is not opened over it. */
  function byNotice(chat: string) {
    opened = true;
    shell.openByNotice(chat);
  }

  onMount(() => {
    const work = shell.store.start();
    const notices = client.notices;
    const tapped = notices?.onOpen((chat) => {
      // Taken, so that a later start of the frame does not open it again.
      void notices.opened();
      byNotice(chat);
    });
    // One that started the app, or came before anything listened.
    void notices?.opened().then((chat) => chat != null && byNotice(chat));

    const off = isPhone ? undefined : keyboard(shell, () => places);
    const unpick = keepSelection(window);
    // The width of a thin scrollbar, so that columns that scroll keep the same text edge.
    const probe = document.body.appendChild(document.createElement('div'));
    probe.style.cssText = 'position:absolute;width:99px;overflow:scroll;scrollbar-width:thin';
    document.documentElement.style.setProperty('--sb', `${probe.offsetWidth - probe.clientWidth}px`);
    probe.remove();
    return () => {
      work.stop();
      off?.();
      unpick();
      tapped?.();
      notices?.shown(null);
    };
  });
</script>

<svelte:window onresize={measure} onkeydown={menuKey} onbeforeunload={(e) => shell.unsaved && e.preventDefault()} />
<svelte:document onvisibilitychange={() => (visible = document.visibilityState !== 'hidden')} />

{#snippet screen(phone: boolean)}
  {#if shell.place === 'activity'}
    <Activity {client} {engine} {phone} {toast} {openChat} />
  {:else if shell.place === 'analysis'}
    <Analysis {client} {phone} />
  {:else if engine}
    <Settings {client} {engine} {phone} {toast} ask={(a) => (shell.ask = a)} {onsettings} onprofiles={() => void shell.store.refresh()} onconnect={prefs.connect} start={shell.section} />
  {/if}
{/snippet}

<div
  bind:this={app}
  class="lm"
  class:mac={!isPhone}
  class:phone={isPhone}
  class:rail={rail}
  class:tight={narrow}
  class:wide={shell.wide}
  class:native={native}
  class:web={!isPhone && client.device().kind === 'browser'}
  class:nolist={shell.nolist}
  class:inchat={isPhone && shell.place === 'chat' && !!shell.openId}
  oncontextmenu={context}
  role="presentation"
>
  {#if native}<div class="drag" data-tauri-drag-region></div>{/if}
  {#if !isPhone}
    <Dock {places} />
    <div class="stage">
      {#if shell.place === 'home'}
        <div class="screen"><Home /></div>
      {:else if shell.place === 'chat'}
        <div class="screen"><ChatScreen /></div>
      {:else}
        <div class="screen module" class:off={shell.away}><AwayNote /><div class="fill">{@render screen(false)}</div></div>
      {/if}
      {#if shell.place === 'chat' || shell.place === 'activity' || shell.place === 'settings'}<Sizer />{/if}
    </div>
    <Picker />
    <Palette {places} />
    <Menu />
  {:else}
    {#if shell.place === 'home' || (shell.from === 'home' && (shell.composing || shell.openId))}
      <PhoneHome />
    {:else if shell.place === 'chat'}
      <PhoneList />
    {:else if module}
      <main class="mod module">
        {#if shell.away}<div class="banner-top"><AwayNote /></div>{/if}
        <div class="fill" class:under={shell.away}>{@render screen(true)}</div>
      </main>
    {/if}
    <PhoneNav {places} />
    {#if shell.place === 'chat' && shell.openId}
      {#key shell.openId}<PhoneChat id={shell.openId} />{/key}
    {:else if shell.composing}
      <Compose />
    {/if}
    <Picker />
    <Actions />
  {/if}
  <!-- On a Mac and in a browser the chat shows it itself, under its top row. -->
  {#if isPhone && shell.didSheet && sheetRun}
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
  /* A tablet's browser has bars, a home line and a keyboard of its own. */
  .mac.web { height: calc(100dvh - var(--keyboard)); padding: var(--safe-top) var(--safe-right) var(--safe-bottom) var(--safe-left); }
  .mac.rail { grid-template: 'nav stage' minmax(0, 1fr) / 168px minmax(0, 1fr); }
  .stage { grid-area: stage; position: relative; }
  .screen { position: absolute; inset: 0; animation: lm-in 160ms ease-out; }
  /* Clear of the system's bars and the camera on every side. The transform makes this the box
     that sheets, toasts and questions are placed in, so they keep clear too. */
  .phone { position: fixed; left: var(--safe-left); right: var(--safe-right); top: 0; height: calc(100dvh - var(--keyboard)); overflow: clip; transform: translateZ(0); }
  /* `clip`, not `hidden`: a box that only hides can still be scrolled by giving something in it
     the focus, which would carry the banner's first line under the clock. */
  .mod { position: absolute; inset: 0 0 calc(80px + var(--safe-bottom) + var(--toast, 0px)); overflow: clip; display: flex; flex-direction: column; }
  .mod .banner-top { flex: none; padding-top: calc(var(--safe-top) + 8px); }
  .mod .fill { position: relative; flex: 1; min-height: 0; }
  .mod .fill.under :global(.lm-scroll) { top: 0; }
  .mod .fill.under :global(.lm-cbar) { display: none; }
  .stage .screen .fill { position: absolute; inset: 0; }
  .stage .screen.off { display: flex; flex-direction: column; }
  .stage .screen.off > :global(.note) { margin: 12px var(--m) 0; }
  .stage .screen.off .fill { position: relative; flex: 1; min-height: 0; }
  /* Covered, so that what scrolls does not run under the window's buttons. */
  .drag { position: fixed; left: 0; right: 0; top: 0; height: 36px; z-index: 5; background: var(--ground); }
  .rail .drag { background: linear-gradient(90deg, var(--plane) 168px, var(--ground) 168px); }
</style>
