<!-- What the chosen AI can do, opened by "/" at the start of a message: below or above the box
     that asked, never over it. On a phone it has a button of its own. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { asSent, closest, firstSkill, narrowed, skillQuery } from '../lib/skills';
  import { useShell } from '../lib/shell.svelte';
  import { HARNESS } from '../lib/words';
  import { placeList } from './place';

  let { where, box, text, onpick }: { where: 'home' | 'chat'; box: HTMLInputElement | HTMLTextAreaElement | undefined; text: string; onpick: (text: string) => void } = $props();
  const shell = useShell();
  const key = $derived(where === 'home' ? 'home' : (shell.openId ?? 'new'));
  const who = $derived(shell.who(where));
  const harness = $derived(shell.store.profiles.find((p) => p.id === who.id)?.harness);
  const folder = $derived(where === 'home' ? shell.homeFolder : (shell.chat?.folder ?? shell.folder));
  const wanted = $derived(text.startsWith('/') && !!who.id);
  const all = $derived(shell.store.skills[`${who.id}\n${folder}`]);
  const query = $derived(skillQuery(text));
  const list = $derived(query === undefined || !all ? [] : narrowed(all, query));

  let focused = $state(false);
  let shut = $state(false);
  let i = $state(0);
  let el = $state<HTMLDivElement>();
  let style = $state('');
  /** The window or the phone's keyboard changed the room there is. */
  let moved = $state(0);
  const open = $derived(focused && !shut && !shell.picker && !shell.away && list.length > 0);

  // The phone's Back closes the list before it leaves the chat.
  $effect(() => {
    if (!open) return;
    const close = () => (shut = true);
    shell.skills = close;
    return () => {
      if (shell.skills === close) shell.skills = null;
    };
  });

  /** A skill was picked and the AI that will answer has not got it. */
  const missing = $derived.by(() => {
    const name = firstSkill(text);
    if (!all || !name || shell.picked[key] !== name || asSent(text, all).skill) return;
    return { name, near: closest(all, name) };
  });

  $effect(() => {
    if (!wanted) return;
    void shell.store.loadSkills(who.id, folder);
    // Asked again after changes only while a skill is being written.
    return () => shell.store.closeSkills();
  });
  $effect(() => {
    void query;
    i = 0;
  });
  // Escape closes it until the line no longer starts a skill.
  $effect(() => {
    if (query === undefined) shut = false;
  });
  $effect(() => {
    const b = box;
    if (!b) return;
    const on = () => (focused = true);
    // Said also while the page with the box is being taken away, when no state may change.
    const off = () => queueMicrotask(() => (focused = document.activeElement === b));
    focused = document.activeElement === b;
    b.addEventListener('focus', on);
    b.addEventListener('blur', off);
    return () => {
      b.removeEventListener('focus', on);
      b.removeEventListener('blur', off);
    };
  });
  // Typing says where the focus is even where no focus event came.
  $effect(() => {
    void text;
    if (box && document.activeElement === box) focused = true;
  });
  $effect(() => {
    if (!open || !el || !box) return;
    void [list, moved];
    const at = (box.closest('.box, .line') ?? box).getBoundingClientRect();
    const view = document.querySelector<HTMLElement>('.lm.phone')?.clientHeight || innerHeight;
    el.style.maxHeight = 'none';
    const { top, height } = placeList(at, el.offsetHeight, view);
    const side = shell.phone ? 'left: 8px; right: 8px' : `left: ${at.left}px; width: ${Math.min(at.width, 560)}px`;
    style = `${side}; top: ${top}px; max-height: ${height}px`;
    el.style.cssText = style;
  });
  $effect(() => {
    void [i, list];
    el?.querySelector('[aria-selected=true]')?.scrollIntoView?.({ block: 'nearest' });
  });

  async function put(value: string) {
    onpick(value);
    await tick();
    box?.focus();
    focused = !!box && document.activeElement === box;
    box?.setSelectionRange(value.length, value.length);
  }
  function pick(name: string) {
    shell.picked[key] = name;
    void put(`/${name} `);
  }
  function keys(e: KeyboardEvent) {
    if (!open || e.isComposing || document.activeElement !== box) return;
    const eat = () => {
      e.preventDefault();
      e.stopImmediatePropagation();
    };
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      eat();
      i = (i + (e.key === 'ArrowDown' ? 1 : -1) + list.length) % list.length;
    } else if ((e.key === 'Enter' && !e.shiftKey && !e.metaKey) || (e.key === 'Tab' && !e.shiftKey)) {
      eat();
      pick(list[i]!.name);
    } else if (e.key === 'Escape') {
      eat();
      shut = true;
    }
  }
</script>

<svelte:window onkeydowncapture={keys} onresize={() => moved++} />

{#if shell.phone && !text}
  <button class="slash" aria-label="Skills" disabled={shell.away} onpointerdown={(e) => e.preventDefault()} onclick={() => put('/')}>/</button>
{/if}
{#if missing}
  <p class="missing" role="status">
    <span>{who.name || HARNESS[harness ?? 'address']} has no skill called {missing.name}.</span>
    {#if missing.near}<button class="btn" onclick={() => pick(missing.near!)}>Use /{missing.near}</button>{/if}
  </p>
{/if}
{#if open}
  <div class="skills" class:touch={shell.phone} bind:this={el} {style}>
    <div class="rows" role="listbox" aria-label="Skills" style="--name: {Math.min(32, Math.max(0, ...list.map((s) => s.name.length)))}ch">
      {#each list as s, n (s.name)}
        <button class="skill" role="option" tabindex="-1" aria-selected={n === i} onpointerdown={(e) => e.preventDefault()} onclick={() => pick(s.name)}>
          <b>{s.name}</b><span>{s.description}</span>
        </button>
      {/each}
    </div>
    <p class="foot">{all!.length} {all!.length === 1 ? 'skill' : 'skills'} · {who.name || HARNESS[harness ?? 'address']}</p>
  </div>
{/if}

<style>
  .skills { position: fixed; z-index: 11; display: flex; flex-direction: column; background: var(--raised); border-radius: var(--r2); box-shadow: var(--shadow), 0 0 0 1px var(--edge); padding: 6px; }
  .rows { flex: 0 1 auto; min-height: 0; overflow-y: auto; overscroll-behavior: contain; }
  .skill { display: flex; align-items: baseline; gap: 16px; width: 100%; min-height: 36px; padding: 6px 12px; border-radius: 9px; text-align: left; color: var(--l1); }
  .skill b { flex: none; width: var(--name); max-width: 45%; font-weight: 600; font-size: 14px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .skill span { min-width: 0; font-size: 13px; color: var(--l3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .skill[aria-selected='true'] { background: var(--lamp-soft); }
  @media (hover: hover) and (pointer: fine) { .skill:hover { background: var(--lit); } .skill[aria-selected='true']:hover { background: var(--lamp-soft); } }
  .touch .skill { flex-direction: column; align-items: stretch; justify-content: center; gap: 0; min-height: 56px; }
  .touch .skill b { width: auto; max-width: 100%; font-size: 16px; }
  .foot { flex: none; margin: 0; padding: 8px 12px 4px; font-size: 13px; color: var(--l3); }
  .slash { flex: none; display: grid; place-items: center; padding: 0; text-align: center; width: 48px; height: 48px; border-radius: 24px; background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); font-size: 20px; color: var(--l2); }
  .missing { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 12px; margin: 8px 0 0; font-size: 13px; color: var(--need); }
</style>
