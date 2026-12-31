<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import Screen from '../activity/Screen.svelte';
  import { carried } from '../lib/carry';
  import { type Client, notSaved } from '../lib/contract';
  import { applyLook } from '../lib/look';
  import Ai from './Ai.svelte';
  import Choice from './Choice.svelte';
  import Data from './Data.svelte';
  import Devices from './Devices.svelte';
  import type { CoreSettings, Engine, TextSize, Theme } from './engine';
  import { findSettings, GROUPS, offered, SECTIONS, type SectionId, size, summaryOf, titleOf } from './logic';
  import { Model, type Toast } from './model.svelte';
  import Switch from './Switch.svelte';
  import './tokens.css';
  import './settings.css';

  let {
    client,
    engine,
    phone = client.device().kind === 'android',
    toast = () => {},
    onsettings = () => {},
    onconnect,
    start,
  }: {
    client: Client;
    engine: Engine;
    phone?: boolean;
    toast?: Toast;
    /** The frame applies theme, text size, motion and navigation. */
    onsettings?: (s: CoreSettings) => void;
    /** A phone with its own samples is offered a Mac. */
    onconnect?: () => void;
    /** The section to open on. */
    start?: SectionId;
  } = $props();

  const model = untrack(() => new Model(engine, client, (t, u) => toast(t, u), (s) => onsettings(s)));
  const ICON: Record<SectionId | 'back' | 'next' | 'find', string> = {
    general: '<path d="M4 7h10M18 7h2M4 17h2M10 17h10"/><circle cx="16" cy="7" r="2"/><circle cx="8" cy="17" r="2"/>',
    look: '<circle cx="12" cy="12" r="8"/><path d="M12 4v16M12 8h6M12 12h8M12 16h6"/>',
    ai: '<path d="M12 4l2 6 6 2-6 2-2 6-2-6-6-2 6-2z"/>',
    devices: '<rect x="3" y="5" width="13" height="10" rx="1.5"/><path d="M2 19h11"/><rect x="16" y="9" width="6" height="11" rx="1.5"/>',
    notify: '<path d="M6 16V11a6 6 0 0112 0v5l2 2H4zM10 21h4"/>',
    data: '<path d="M12 3l8 3v6c0 5-3.500 8-8 9-4.500-1-8-4-8-9V6z"/>',
    keys: '<rect x="3" y="6" width="18" height="12" rx="2"/><path d="M7 10h.01M11 10h.01M15 10h.01M8 14h8"/>',
    about: '<circle cx="12" cy="12" r="8"/><path d="M12 11v5M12 8h.01"/>',
    back: '<path d="M19 12H5M11 6l-6 6 6 6"/>',
    next: '<path d="M9 6l6 6-6 6"/>',
    find: '<circle cx="11" cy="11" r="6"/><path d="M20 20l-4.500-4.500"/>',
  };
  const web = untrack(() => client.device().kind === 'browser');
  const go = web ? '⌥' : '⌘';
  const KEYS: [string, [string, string][]][] = [
    ['Go to', [['Home', `${go} 1`], ['Chat', `${go} 2`], ['Activity', `${go} 3`], ['Analysis', `${go} 4`], ['Settings', `${go} 5`]]],
    ['Tasks', [['New chat', 'T'], ['Stop this task', '.'], ['Next chat', 'J'], ['Previous chat', 'K']]],
    ['Anywhere', [['Search and commands', web ? '⌥ /' : '⌘ K'], ['Write a message', '/'], ['Light or dark', 'D'], ['Help', '?'], ['Close', 'Esc']]],
  ];
  const THEMES: [Theme, string, string][] = [['dark', 'Dark', 'Dark'], ['light', 'Light', 'Light'], ['system', 'Match the device', 'Matches device']];
  const SIZES: [TextSize, string][] = [['small', 'Small'], ['standard', 'Default'], ['large', 'Large']];

  const was = carried('settings', (): { section: SectionId | null; q: string } => ({ section, q }));
  let section = $state<SectionId | null>(
    untrack(() => {
      // What was being looked for is on the phone's first page.
      if (phone && was?.q) return null;
      return was?.section ?? start ?? (phone ? null : 'general');
    }),
  );
  let q = $state(was?.q ?? '');
  let lit = $state<string | null>(null);
  let slide = $state('');
  let root = $state<HTMLElement>();
  let scroller = $state<HTMLDivElement>();
  let indexTop = 0;
  let litTimer = 0;

  const s = $derived(model.settings);
  const sections = $derived(SECTIONS.filter(([id]) => offered(id) && (!phone || id !== 'keys')));
  const caret = $derived(sections.findIndex(([id]) => id === section));
  const hits = $derived(findSettings(q, phone).filter((h) => !(web && h.row === 'openAtLogin')));
  const sizeName = $derived(SIZES.find((o) => o[0] === s?.textSize)?.[1].toLowerCase() ?? '');

  function summary(id: SectionId): string {
    if (!s) return '';
    if (id === 'general') return `Opens ${s.openFirst === 'home' ? 'Home' : 'the last chat'}${s.openAtLogin && !web ? ' at login' : ''}`;
    if (id === 'look') return `${THEMES.find((t) => t[0] === s.theme)?.[2]}, ${sizeName} text`;
    if (id === 'ai') {
      const d = model.ai?.connections.find((c) => c.isDefault);
      if (!model.ai) return '';
      return d ? `${d.name} is the default` : 'No profile yet';
    }
    if (id === 'devices') {
      // What has not been read is not claimed.
      if (!model.devices) return '';
      const n = model.devices.devices.length;
      return n ? `${n} paired with this Mac` : 'Only this Mac';
    }
    if (id === 'notify') return summaryOf.notify(s);
    if (id === 'data') {
      const st = model.storage;
      if (!st) return '';
      const total = st.chats + st.activity;
      return total ? `${size(total)} on this Mac` : 'Nothing stored yet';
    }
    if (id === 'keys') return 'Hold Option to see keys';
    return model.info ? `Version ${model.info.version}` : '';
  }

  async function open(id: SectionId | null, row?: string) {
    const from = section;
    if (phone && !from) indexTop = scroller?.scrollTop ?? 0;
    section = id;
    q = '';
    lit = row ?? null;
    if (phone && from !== id) slide = id ? 'se-in' : 'se-out';
    await tick();
    const key = phone ? (id ? 'back' : `go-${from}`) : `go-${id}`;
    root?.querySelector<HTMLElement>(`[data-k="${key}"]`)?.focus({ preventScroll: true });
    if (scroller) scroller.scrollTop = phone && !id ? indexTop : 0;
    if (!row) return;
    const t = root?.querySelector<HTMLElement>(`[data-row="${row}"]`);
    t?.scrollIntoView({ block: 'center' });
    (t?.matches('[data-k]') ? t : t?.querySelector<HTMLElement>('input:checked,input,button'))?.focus({ preventScroll: true });
    clearTimeout(litTimer);
    litTimer = window.setTimeout(() => (lit = null), 1800);
  }

  const inMain = () => [...(root?.querySelectorAll<HTMLElement>('.se-cols > main input[type=radio]:checked, .se-cols > main input:not([type=radio]), .se-cols > main button') ?? [])];

  function onkeydown(e: KeyboardEvent) {
    const a = document.activeElement as HTMLElement;
    if (a.matches('[data-find]')) {
      if (e.key === 'Enter' && hits[0]) {
        e.preventDefault();
        void open(hits[0].section, hits[0].row);
      } else if (e.key === 'Escape' && q) {
        e.preventDefault();
        e.stopPropagation();
        q = '';
      } else if (e.key === 'ArrowDown') {
        e.preventDefault();
        root?.querySelector<HTMLElement>('.se-hits button, .se-nav[aria-current]')?.focus();
      }
      return;
    }
    if (e.key === 'Escape' && phone && section) {
      e.preventDefault();
      e.stopPropagation();
      return void open(null);
    }
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const ud = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
    const eat = () => {
      e.preventDefault();
      e.stopPropagation();
    };
    if (a.matches('.se-hits button') && ud) {
      eat();
      const all = [...(root?.querySelectorAll<HTMLElement>('.se-hits button') ?? [])];
      return void all[all.indexOf(a) + ud]?.focus();
    }
    if (phone) return;
    if (a.matches('.se-nav')) {
      if (ud) {
        eat();
        const next = sections[Math.max(0, Math.min(sections.length - 1, caret + ud))]![0];
        void open(next);
      } else if (e.key === 'ArrowRight' || e.key === 'Enter') {
        eat();
        inMain()[0]?.focus();
      }
    } else if (a.closest('.se-cols > main') && !a.matches('input:not([type=radio])')) {
      if (ud) {
        eat();
        const all = inMain();
        all[Math.max(0, Math.min(all.length - 1, all.indexOf(a) + ud))]?.focus();
      } else if (e.key === 'ArrowLeft' && !a.matches('input')) {
        eat();
        root?.querySelector<HTMLElement>('.se-nav[aria-current]')?.focus();
      }
    }
  }

  // Theme, text size and motion are applied here too, so a change is seen at once.
  $effect(() => {
    if (s) applyLook(s);
  });

  onMount(() => {
    void model.load();
    const stop = client.onChange(() => void model.load());
    return () => {
      stop();
      clearTimeout(litTimer);
    };
  });
</script>

{#snippet icon(n: keyof typeof ICON)}<svg class="se-ic" viewBox="0 0 24 24" aria-hidden="true">{@html ICON[n]}</svg>{/snippet}

{#snippet find()}
  <div class="se-find">
    <label>{@render icon('find')}<span class="se-sr">Find a setting</span><input type="search" data-k="find" data-find placeholder="Find a setting" bind:value={q} autocomplete="off" /></label>
    <div class="se-hits" aria-live="polite">
      {#if q.trim()}
        {#each hits as h (h.row)}
          <button onclick={() => open(h.section, h.row)}><span>{h.name}</span><small>{titleOf(h.section)}</small></button>
        {:else}
          <p>No setting matches that</p>
        {/each}
      {/if}
    </div>
  </div>
{/snippet}

{#snippet navItem(id: SectionId)}
  <button class="se-nav" data-k="go-{id}" aria-current={!phone && section === id ? 'page' : undefined} onclick={() => open(id)}>
    {@render icon(id)}<span><b>{titleOf(id)}</b><small>{summary(id)}</small></span>
  </button>
{/snippet}

{#snippet access(cls: string)}
  <section class="se-group {cls}" class:se-lit={lit === 'access'} data-row="access">
    <h2>What the AI may do</h2>
    <div class="se-card"><div class="se-row"><div class="se-txt"><span class="se-name">Full access: it can change files and run commands on this Mac</span><span class="se-help">A new chat starts in the work folder <code>~/Lemnos</code></span></div></div></div>
  </section>
{/snippet}

{#snippet preview(kind: Theme)}
  <span class="se-pv">
    {#each kind === 'system' ? ['d', 'l'] : [kind === 'dark' ? 'd' : 'l'] as t}
      {@const [g, p, i] = t === 'd' ? ['dark-ground', 'dark-plane', 'dark-text'] : ['light-ground', 'light-plane', 'light-text']}
      <span class="se-win" style="background:var(--pv-{g})"><span style="background:var(--pv-{p})"><i style="background:var(--pv-{i});width:70%"></i><i style="background:var(--pv-{i});width:45%"></i></span><span><i style="background:var(--pv-{i});width:80%"></i><i style="background:var(--pv-{i});width:60%"></i><b></b></span></span>
    {/each}
  </span>
{/snippet}

{#snippet body(id: SectionId)}
  {@const gone = client.device().away}
  {@const unsaved = gone && ((id === 'ai' && !model.ai) || (id === 'devices' && !model.devices) || (id === 'data' && !model.storage))}
  {#if unsaved}
    <p class="se-failed" role="alert">{notSaved(client.device())}</p>
    <p class="se-again"><button class="se-btn" onclick={() => model.load()}>Try again</button></p>
  {:else}
  <!-- Away, nothing here can be changed but this device's own look. -->
  <fieldset class="se-off" disabled={gone && id !== 'look' && id !== 'about'}>
  {#if model.failed && !gone}
    <p class="se-failed" role="alert">Could not reach the engine.</p>
    <p class="se-again"><button class="se-btn" onclick={() => model.load()}>Try again</button></p>
  {/if}
  {#if !s}
    {#if !model.failed}<p class="se-note" role="status">Reading your settings</p>{/if}
  {:else if id === 'general'}
    <section class="se-group">
      <h2>Starting up</h2>
      <div class="se-card">
        {#if !web}<Switch {phone} id="openAtLogin" name="Open at login" help="Lemnos starts when this Mac does" lit={lit === 'openAtLogin'} checked={s.openAtLogin} onchange={(v) => void model.set({ openAtLogin: v })} />{/if}
        <Choice {phone} id="openFirst" name="Open first" help="What you see when Lemnos opens" lit={lit === 'openFirst'} options={[['home', 'Home'], ['lastChat', 'Last chat']]} value={s.openFirst} onchange={(v) => void model.set({ openFirst: v as CoreSettings['openFirst'] })} />
      </div>
    </section>
    <section class="se-group">
      <h2>While working</h2>
      <div class="se-card">
        <Switch {phone} id="askBeforeStop" name="Ask before stopping a task" help="So a task is not stopped by mistake" lit={lit === 'askBeforeStop'} checked={s.askBeforeStop} onchange={(v) => void model.set({ askBeforeStop: v })} />
        {#if offered('soundWhenDone')}<Switch {phone} id="soundWhenDone" name="Sound when a task is done" help="A short, quiet chime" lit={lit === 'soundWhenDone'} checked={s.soundWhenDone} onchange={(v) => void model.set({ soundWhenDone: v })} />{/if}
      </div>
    </section>
  {:else if id === 'look'}
    <section class="se-group">
      <h2>Theme</h2>
      <div data-row="theme" class={lit === 'theme' ? 'se-lit' : ''}>
        <fieldset class="se-themes">
          <legend class="se-sr">Theme</legend>
          {#each THEMES as [v, label] (v)}
            <label>{@render preview(v)}<span><input type="radio" name="se-theme" value={v} checked={s.theme === v} onchange={() => void model.set({ theme: v })} /> {label}</span></label>
          {/each}
        </fieldset>
      </div>
    </section>
    {#if !phone}
      <section class="se-group">
        <div class="se-card">
          <Choice {phone} id="nav" name="Modules: Dock or Rail" help="Where Home, Chat and the rest sit" lit={lit === 'nav'} options={[['dock', 'Dock'], ['rail', 'Rail']]} value={s.navigation} onchange={(v) => void model.set({ navigation: v as CoreSettings['navigation'] })} />
        </div>
      </section>
    {/if}
    <section class="se-group">
      <h2>Reading</h2>
      <div class="se-card">
        <Choice {phone} id="textSize" name="Text size" help="For messages and answers" lit={lit === 'textSize'} options={SIZES} value={s.textSize} onchange={(v) => void model.set({ textSize: v as TextSize })} />
        <p class="se-sample se-size-{s.textSize === 'small' ? 's' : s.textSize === 'large' ? 'l' : 'm'}">The lamp is lit. Your notes are ready to read.</p>
        <Switch {phone} id="reduceMotion" name="Reduce motion" help="Things appear without sliding" lit={lit === 'reduceMotion'} checked={s.reduceMotion} onchange={(v) => void model.set({ reduceMotion: v })} />
      </div>
    </section>
  {:else if id === 'ai'}
    <Ai {model} {phone} {lit} />
    {@render access(phone ? '' : 'se-narrow')}
  {:else if id === 'devices'}
    <Devices {model} {phone} {lit} {onconnect} />
  {:else if id === 'notify'}
    <section class="se-group">
      <h2>Tell me</h2>
      <div class="se-card">
        <Switch {phone} id="notifyDone" name="When a task is done" lit={lit === 'notifyDone'} checked={s.notifyDone} onchange={(v) => void model.set({ notifyDone: v })} />
        <Switch {phone} id="notifyNeeds" name="When a task needs you" help="It has a question or cannot go on" lit={lit === 'notifyNeeds'} checked={s.notifyNeeds} onchange={(v) => void model.set({ notifyNeeds: v })} />
        <Switch {phone} id="notifyFailed" name="When a task fails" lit={lit === 'notifyFailed'} checked={s.notifyFailed} onchange={(v) => void model.set({ notifyFailed: v })} />
      </div>
    </section>
    <section class="se-group">
      <h2>Quiet hours</h2>
      <div class="se-card">
        <Switch {phone} id="quiet" name="Quiet hours" help="No sounds or notices in this time" lit={lit === 'quiet'} checked={s.quietHours} onchange={(v) => void model.set({ quietHours: v })} />
        {#if s.quietHours}
          {#each [['quietFrom', 'From'], ['quietTo', 'Until']] as const as [k, label] (k)}
            <div class="se-row"><div class="se-txt"><span class="se-name" id="se-l-{k}">{label}</span></div><input class="se-time" type="time" value={s[k]} aria-labelledby="se-l-{k}" onchange={(e) => e.currentTarget.value && void model.set({ [k]: e.currentTarget.value })} /></div>
          {/each}
        {/if}
      </div>
    </section>
  {:else if id === 'data'}
    <Data {model} {phone} {lit} />
  {:else if id === 'keys'}
    {#each KEYS as [head, list] (head)}
      <section class="se-group" data-row={head === 'Go to' ? 'keys' : undefined}>
        <h2>{head}</h2>
        <div class="se-card">{#each list as [name, key] (name)}<div class="se-row se-slim"><span class="se-txt">{name}</span><kbd>{key}</kbd></div>{/each}</div>
      </section>
    {/each}
    <p class="se-note">While typing, hold Option with the key.</p>
  {:else}
    <div data-row="version" class={lit === 'version' ? 'se-lit' : ''}>
      <section class="se-group"><h2>Lemnos</h2><div class="se-card"><div class="se-row"><div class="se-txt"><span class="se-name">Version</span></div><span class="se-val">{model.info?.version ?? 'not known'}</span></div></div></section>
    </div>
    <div data-row="licences" class={lit === 'licences' ? 'se-lit' : ''}>
      <section class="se-group"><h2>Licences</h2><div class="se-card">{#each ['Hanken Grotesk', 'JetBrains Mono'] as font (font)}<div class="se-row"><div class="se-txt"><span class="se-name">{font}</span></div><span class="se-val">SIL Open Font Licence 1.1</span></div>{/each}</div></section>
    </div>
  {/if}
  </fieldset>
  {/if}
{/snippet}

<Screen title={section && phone ? titleOf(section) : 'Settings'} {phone} bar={!section} bind:el={scroller}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:this={root} {onkeydown}>
    {#if !phone}
      {@const sec = section ?? 'general'}
      <div class="se se-mac">
        <header><h1>Settings</h1><h2 class="se-title">{titleOf(sec)}</h2>{@render find()}</header>
        <div class="se-cols">
          <nav aria-label="Settings sections">
            <i class="se-caret" style="transform:translateY({Math.max(0, caret) * 64}px)"></i>
            {#each sections as [id] (id)}{@render navItem(id)}{/each}
          </nav>
          <main><p class="se-lead">{summary(sec)}</p>{#key sec}{@render body(sec)}{/key}</main>
          {#if sec === 'look' || sec === 'ai' || sec === 'devices'}
            <aside class="se-aside">
              {#if sec === 'ai'}
                {@render access('')}
              {:else if sec === 'devices'}
                <h2>How pairing works</h2>
                <ol class="se-steps"><li>Choose Pair a device here.</li><li>On a phone, open Lemnos and tap Scan the code, or Type it instead.</li><li>A browser opens the address shown and takes the digits.</li></ol>
              {:else if s}
                <h2>Preview</h2>
                <div class="se-mini se-mini-{s.textSize === 'small' ? 's' : s.textSize === 'large' ? 'l' : 'm'}" class:se-mini-rail={s.navigation === 'rail'} aria-hidden="true"><nav><i class="on"></i><i></i><i></i><i></i><i></i></nav><div><b></b><em></em><i></i><i></i><i></i><i></i></div></div>
                <p class="se-note">{SIZES.find((o) => o[0] === s.textSize)?.[1]} text, {s.navigation === 'rail' ? 'rail on the left' : 'dock at the bottom'}.</p>
              {/if}
            </aside>
          {/if}
        </div>
      </div>
    {:else if !section}
      <div class="se se-phone {slide}">
        <h1 class="se-big">Settings</h1>
        {@render find()}
        {#each GROUPS as group (group[0])}<div class="se-card se-index">{#each group.filter(offered) as id (id)}{@render navItem(id)}{/each}</div>{/each}
      </div>
    {:else}
      <div class="se se-phone {slide}">
        <header class="se-head"><button class="se-back" data-k="back" aria-label="Back to Settings" onclick={() => open(null)}>{@render icon('back')}</button><h1>{titleOf(section)}</h1></header>
        <p class="se-lead">{summary(section)}</p>
        {@render body(section)}
      </div>
    {/if}
  </div>
</Screen>
