<script lang="ts">
  import { tick } from 'svelte';
  import { carried } from '../lib/carry';
  import { dayName } from '../activity/format';
  import type { MenuItem } from '../lib/contract';
  import Menu from '../activity/Menu.svelte';
  import { menus, pointOf } from '../activity/menus.svelte';
  import type { PairedDevice } from './engine';
  import type { Model } from './model.svelte';
  import PairSheet from './PairSheet.svelte';
  import RenameSheet from './RenameSheet.svelte';
  import Switch from './Switch.svelte';
  import { browserProblem } from './words';

  let { model, phone, lit, onconnect }: { model: Model; phone: boolean; lit: string | null; onconnect?: () => void } = $props();
  const menu = menus(() => model.client);
  let confirm = $state<string | null>(null);
  const was = carried('devices', (): { renaming: string | null; pairing: boolean } => ({ renaming, pairing }));
  let renaming = $state<string | null>(was?.renaming ?? null);
  let pairing = $state(was?.pairing ?? false);
  let root = $state<HTMLElement>();

  const list = $derived(model.devices?.devices ?? []);
  const renamed = $derived(list.find((d) => d.id === renaming));
  const browser = $derived(model.devices?.browser);

  const seen = (d: PairedDevice) => {
    if (d.current) return 'This device';
    if (d.connected) return 'Connected now';
    if (!d.lastSeen) return 'Not seen yet';
    const at = Date.parse(d.lastSeen);
    if (Number.isNaN(at)) return `Last seen ${d.lastSeen}`;
    const day = dayName(at);
    return `Last seen ${day === 'Today' || day === 'Yesterday' ? day.toLowerCase() : `on ${day}`}`;
  };
  const access = $derived.by(() => {
    if (!browser) return '';
    if (!browser.enabled) return 'Off. For an iPad or another computer. Needs Tailscale.';
    return browserProblem(browser) ?? `Ready at ${browser.address}`;
  });
  const focus = async (key: string) => {
    await tick();
    root?.querySelector<HTMLElement>(`[data-k="${key}"]`)?.focus({ preventScroll: true });
  };
  function ask(id: string) {
    confirm = id;
    void focus(`keep-${id}`);
  }
  function keep(id: string) {
    confirm = null;
    void focus(`ask-${id}`);
  }
  async function remove(d: PairedDevice) {
    confirm = null;
    await model.attempt(async () => {
      model.devices = await model.engine.call('device_remove', { id: d.id });
      model.toast(`${d.name} removed`);
    });
    void focus('pair');
  }
  const rename = (id: string, name: string) =>
    model.attempt(async () => {
      model.devices = await model.engine.call('device_rename', { id, name });
    });
  const itemsFor = (d: PairedDevice): MenuItem[] => [
    { label: 'Rename', run: () => (renaming = d.id) },
    '-',
    { label: 'Remove', danger: true, run: () => ask(d.id) },
  ];
  function more(e: MouseEvent, d: PairedDevice) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu.show(itemsFor(d), r.left, r.bottom + 4, !e.detail);
  }
  function context(e: MouseEvent) {
    const row = (e.target as Element).closest<HTMLElement>('[data-dev]');
    const d = row && list.find((x) => x.id === row.dataset.dev);
    if (phone || !d) return;
    e.preventDefault();
    const at = pointOf(e, row);
    menu.show(itemsFor(d), at.x, at.y, at.keyboard);
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && confirm) {
      e.preventDefault();
      e.stopPropagation();
      keep(confirm);
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div bind:this={root} oncontextmenu={context} {onkeydown}>
  {#if onconnect}
    <section class="se-group">
      <h2>Your Mac</h2>
      <div class="se-card"><div class="se-row"><div class="se-txt"><span class="se-name">Sample data on this phone</span><span class="se-help">Your data and the work stay on the Mac</span></div><button class="se-btn" onclick={onconnect}>Connect</button></div></div>
    </section>
  {/if}
  <section class="se-group">
    <h2>Your devices</h2>
    <div class="se-card">
      <div data-row="list" class={lit === 'list' ? 'se-lit' : ''}>
        <div class="se-row"><div class="se-txt"><span class="se-name">This Mac</span><span class="se-help">{model.info?.deviceName ? `${model.info.deviceName}, does the work` : 'Does the work'}</span></div></div>
        {#each list as d (d.id)}
          {#if confirm === d.id}
            <div class="se-row se-confirm" role="group" aria-label="Remove {d.name}">
              <div class="se-txt"><span class="se-name">Remove {d.name}?</span><span class="se-help">It will need a new code to connect again</span></div>
              <div class="se-actions">
                <button class="se-btn" data-k="keep-{d.id}" onclick={() => keep(d.id)}>Cancel</button>
                <button class="se-btn se-danger" onclick={() => remove(d)}>Remove</button>
              </div>
            </div>
          {:else}
            <div class="se-row" data-dev={d.id}>
              <div class="se-txt"><span class="se-name">{d.name}</span><span class="se-help">{seen(d)}</span></div>
              <div class="se-devacts">
                {#if phone}<button class="se-btn" aria-label="Rename {d.name}" onclick={() => (renaming = d.id)}>Rename</button>{/if}
                <button class="se-btn" data-k="ask-{d.id}" aria-label="Remove {d.name}" onclick={() => ask(d.id)}>Remove</button>
                {#if !phone}<button class="se-more" aria-label="More for {d.name}" aria-haspopup="menu" onclick={(e) => more(e, d)}>⋯</button>{/if}
              </div>
            </div>
          {/if}
        {/each}
      </div>
    </div>
  </section>
  <section class="se-group" class:se-lit={lit === 'pair'} data-row="pair">
    <button class="se-btn se-main" class:se-wide={phone} data-k="pair" onclick={() => (pairing = true)}>Pair a device</button>
    <p class="se-note">A paired device can give tasks to this Mac.</p>
  </section>
  {#if browser}
    <section class="se-group">
      <div class="se-card">
        <Switch {phone} id="browser" name="Browser access" help={access} lit={lit === 'browser'} checked={browser.enabled} onchange={(enabled) => void model.attempt(async () => { model.devices = await model.engine.call('browser_access_set', { enabled }); })} />
      </div>
    </section>
  {/if}
</div>

{#if menu.open}<Menu {...menu.open} onclose={menu.close} />{/if}
{#if pairing}<PairSheet {model} {phone} onclose={() => (pairing = false)} />{/if}
{#if renamed}
  <RenameSheet title="Rename device" {phone} name={renamed.name} taken={list.filter((d) => d.id !== renamed.id).map((d) => d.name)} onclose={() => (renaming = null)} onsave={(name) => void rename(renamed.id, name)} />
{/if}
