<!-- The interface: what the device is, and then the app or what stands in its place. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { Client as Link } from '../lib/client/client';
  import { openLink } from '../lib/client/open-link';
  import App from './App.svelte';
  import { longPress } from './frame/longpress';
  import { carry } from './lib/carry';
  import type { Native } from './lib/engine';
  import { backHistory, SMALL, trackKeyboard } from './lib/host';
  import { Session } from './lib/session.svelte';
  import type { Prefs, Shell } from './lib/shell.svelte';
  import Gate from './states/Gate.svelte';
  import './tokens.css';

  let { client, host = false, native = {} }: { client: Link; host?: boolean; native?: Native } = $props();
  const session = untrack(() => new Session(client, host, native));
  let shell = $state.raw<Shell | null>(null);
  // A phone's app is always a phone; a browser is one while its window is small.
  const small = matchMedia(SMALL);
  let narrow = $state(small.matches);
  const phone = $derived(session.info.platform === 'android' || narrow);
  $effect(() => {
    const look = () => {
      if (narrow !== small.matches) carry();
      narrow = small.matches;
    };
    small.addEventListener('change', look);
    return () => small.removeEventListener('change', look);
  });

  const prefs: Prefs = {
    get settings() {
      return session.settings;
    },
    set: (patch) => session.set(patch),
    retry: () => session.retry(),
    get connect() {
      return session.info.role === 'samples'
        ? () => {
            session.connecting = true;
            void session.refresh();
          }
        : undefined;
    },
    get notice() {
      return session.notice;
    },
  };

  const inApp = () => (session.phase === 'app' ? shell : null);
  const back = {
    get canGoBack() {
      return session.connecting || !!inApp()?.canGoBack;
    },
    handleBack(): boolean {
      if (session.connecting) {
        session.connecting = false;
        void session.retry();
        return true;
      }
      return inApp()?.handleBack() ?? false;
    },
  };
  const history = backHistory(back);
  $effect(() => {
    if (back.canGoBack) untrack(history.hold);
  });

  // The Mac keeps its window hidden until told that something is drawn; after a second it is
  // shown as it stands.
  let waited = $state(false);
  let told = false;
  $effect(() => {
    if (told || (session.phase === 'loading' && !waited)) return;
    told = true;
    // A timer, not a frame callback: a hidden window draws no frames.
    setTimeout(() => client.shown());
  });
  $effect(() => {
    document.documentElement.dataset.platform = session.info.platform;
  });

  onMount(() => {
    const longest = setTimeout(() => (waited = true), 1000);
    window.lemnos = {
      handleBack: () => back.handleBack(),
      theme: document.documentElement.dataset.theme === 'light' ? 'light' : 'dark',
    };
    const stop = session.start();
    const keyboard = trackKeyboard();
    const press = longPress(window);
    return () => {
      clearTimeout(longest);
      stop();
      keyboard();
      press();
      history.stop();
      delete window.lemnos;
    };
  });

  /** A link leaves Lemnos; the app's window would otherwise go nowhere. */
  function link(event: MouseEvent) {
    const a = (event.target as Element).closest<HTMLAnchorElement>('a[href]');
    if (!a || !/^(https?|mailto):/i.test(a.getAttribute('href') ?? '')) return;
    event.preventDefault();
    openLink(a.href);
  }
  /** A file dropped where nothing takes it must not replace the app with itself. */
  function keepFiles(event: DragEvent) {
    if (!event.defaultPrevented && event.dataTransfer?.types.includes('Files')) event.preventDefault();
  }
</script>

<svelte:window onclick={link} ondragover={keepFiles} ondrop={keepFiles} />

{#if session.phase === 'app'}
  {#key `${session.epoch} ${phone}`}
    <App {phone} client={session.client} engine={session.engine} {prefs} onsettings={(s) => session.took(s)} onshell={(s) => (shell = s)} />
  {/key}
{:else}
  <Gate {session} />
{/if}
