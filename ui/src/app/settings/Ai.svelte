<!-- Profiles: one account with one harness, or one own address. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { carried } from '../lib/carry';
  import { menus, pointOf } from '../activity/menus.svelte';
  import Menu from '../activity/Menu.svelte';
  import Sheet from '../activity/Sheet.svelte';
  import type { MenuItem } from '../lib/contract';
  import type { AiConnection, AiTool } from './engine';
  import type { Ask } from '../lib/shell.svelte';
  import { accountLine, type ProfileErrors, type ProfileForm, profileProblems } from './logic';
  import type { Model } from './model.svelte';
  import { CHIPS, modelName } from '../lib/models';
  import ModelList from './ModelList.svelte';
  import RenameSheet from './RenameSheet.svelte';

  let { model, phone, lit, ask }: { model: Model; phone: boolean; lit: string | null; ask: (a: Ask) => void } = $props();

  const TOOLS: [AiTool, string][] = [['claude', 'Claude'], ['codex', 'Codex'], ['command_code', 'Command Code']];
  const menu = menus(() => model.client);
  const was = carried('ai', (): { form: ProfileForm | null; renaming: string | null } => ({ form, renaming }));
  let form = $state<ProfileForm | null>(was?.form ?? null);
  let errors = $state<ProfileErrors>({});
  let saving = $state(false);
  let testing = $state<Record<string, boolean>>({});
  let chosen = $state<string | null>(null);
  let renaming = $state<string | null>(was?.renaming ?? null);
  let picking = $state<string | null>(null);
  let root = $state<HTMLElement>();

  const all = $derived(model.ai?.connections ?? []);
  const byTool = $derived([
    ...TOOLS.map(([tool, name]) => ({ name, list: all.filter((c) => c.target.kind === 'tool' && c.target.tool === tool) })),
    { name: 'Your own addresses', list: all.filter((c) => c.target.kind === 'endpoint') },
  ].filter((g) => g.list.length));
  const sheeted = $derived(all.find((c) => c.id === chosen));
  const renamed = $derived(all.find((c) => c.id === renaming));
  const picked = $derived(all.find((c) => c.id === picking));

  const modelsOf = (c: AiConnection) => c.models ?? model.profiles.find((p) => p.id === c.id)?.models ?? [];
  const modelOf = (c: AiConnection) => c.target.model || (c.target.kind === 'tool' ? modelsOf(c)[0] : '') || '';
  const focus = async (key: string) => {
    await tick();
    root?.querySelector<HTMLElement>(`[data-k="${key}"]`)?.focus({ preventScroll: true });
  };

  async function test(c: AiConnection) {
    if (testing[c.id]) return;
    testing[c.id] = true;
    await model.attempt(async () => {
      model.ai = await model.engine.call('ai_connection_test', { id: c.id });
    });
    testing[c.id] = false;
  }
  async function makeDefault(c: AiConnection) {
    await model.attempt(async () => {
      model.ai = await model.engine.call('ai_default_set', { id: c.id });
    });
    await focus(`test-${c.id}`);
  }
  /** The key and the profile cannot be got back, so it is asked first. */
  function askRemove(c: AiConnection) {
    // The engine gives the default to the first that is left.
    const next = c.isDefault ? all.find((x) => x.id !== c.id) : undefined;
    const text = [
      c.hasKey && 'Its key is deleted from this Mac.',
      'Its chats stay. Give them to another AI to carry on.',
      next && `${next.name} becomes the default.`,
    ];
    ask({ title: `Remove ${c.name}?`, text: text.filter(Boolean).join(' '), confirm: 'Remove', danger: true, run: () => void remove(c) });
  }
  async function remove(c: AiConnection) {
    await model.attempt(async () => {
      const outcome = await model.engine.call('ai_connection_remove', { id: c.id });
      model.ai = await model.engine.call('ai_view', null);
      const undo = outcome.undo;
      model.toast(
        `${c.name} removed`,
        undo
          ? () =>
              void model.attempt(async () => {
                await model.engine.call('undo', { undo });
                model.ai = await model.engine.call('ai_view', null);
              })
          : undefined,
      );
    });
  }
  const save = (c: AiConnection, patch: Partial<{ name: string; model: string }>) =>
    model.attempt(async () => {
      model.ai = await model.engine.call('ai_connection_save', {
        draft: {
          id: c.id,
          name: patch.name ?? c.name,
          target: patch.model === undefined ? c.target : { ...c.target, model: patch.model },
          key: null,
        },
      });
    });

  function start(harness: ProfileForm['harness']) {
    form = { harness, name: '', account: 'own', path: '', url: '', key: '' };
    errors = {};
    void focus('p-name');
  }
  function cancel() {
    const own = form?.harness === 'address';
    form = null;
    void focus(own ? 'add-own' : 'add');
  }
  async function submit(e: SubmitEvent) {
    e.preventDefault();
    const f = form;
    if (!f || saving) return;
    errors = profileProblems(f, all.map((c) => c.name));
    const bad = Object.keys(errors)[0];
    if (bad) return void focus(`p-${bad}`);
    saving = true;
    const name = f.name.trim();
    const second = f.harness === 'claude';
    try {
      model.ai = await model.engine.call('ai_connection_save', {
        draft: {
          id: null,
          name,
          target:
            f.harness === 'address'
              ? { kind: 'endpoint', address: f.url.trim(), model: '' }
              : {
                  kind: 'tool',
                  tool: f.harness,
                  model: null,
                  token_file: second && f.account === 'token' ? f.path.trim() : null,
                  config_folder: second && f.account === 'folder' ? f.path.trim() : null,
                },
          key: f.harness === 'address' ? f.key.trim() || null : null,
        },
      });
      // The key leaves memory with the form.
      form = null;
      model.toast(`${name} added`);
      const added = model.ai.connections.find((c) => c.name === name);
      if (added) void focus(`test-${added.id}`);
    } catch (error) {
      errors = { name: error instanceof Error ? error.message : 'Could not add it' };
      void focus('p-name');
    }
    saving = false;
  }

  function itemsFor(c: AiConnection): MenuItem[] {
    return [
      { label: 'Make default', off: c.isDefault, run: () => void makeDefault(c) },
      { label: 'Rename', run: () => (renaming = c.id) },
      '-',
      { label: 'Remove', danger: true, run: () => askRemove(c) },
    ];
  }
  function more(e: MouseEvent, c: AiConnection) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu.show(itemsFor(c), r.left, r.bottom + 4, !e.detail);
  }
  function context(e: MouseEvent) {
    const t = e.target as Element;
    const row = t.closest<HTMLElement>('[data-prof]');
    const c = row && all.find((x) => x.id === row.dataset.prof);
    if (phone || !c || t.closest('input[type=text]')) return;
    e.preventDefault();
    const at = pointOf(e, row);
    menu.show(itemsFor(c), at.x, at.y, at.keyboard);
  }
</script>

{#snippet radios(name: string, legend: string, cls: string, options: [string, string][], value: string, pick: (v: string) => void)}
  <fieldset class={cls}>
    <legend class="se-sr">{legend}</legend>
    {#each options as [v, label] (v)}
      <label title={v}><input type="radio" {name} value={v} checked={v === value} onchange={() => pick(v)} /><span>{label}</span></label>
    {/each}
  </fieldset>
{/snippet}

{#snippet status(c: AiConnection)}
  <span class="se-ok" role="status">{c.status.state === 'working' && !testing[c.id] ? ' · Works' : ''}</span>
  {#if c.status.state === 'failed' && !testing[c.id]}<span class="se-bad" role="alert">{c.status.reason}</span>{/if}
{/snippet}

{#snippet field(k: 'name' | 'path' | 'url' | 'key', label: string, placeholder: string, type = 'text')}
  <label class="se-field">
    <span>{label}</span>
    <input {type} data-k="p-{k}" bind:value={form![k]} {placeholder} autocomplete="off" autocapitalize="off" spellcheck="false" aria-invalid={errors[k] ? true : undefined} aria-describedby={errors[k] ? `se-e-${k}` : undefined} />
    {#if errors[k]}<em id="se-e-{k}">{errors[k]}</em>{/if}
  </label>
{/snippet}

{#snippet theForm()}
  {@const f = form!}
  <h2>{f.harness === 'address' ? 'Your own address' : 'New profile'}</h2>
  <form class="se-form" novalidate onsubmit={submit}>
    {#if f.harness !== 'address'}
      {@render radios('pai', 'AI', 'se-seg se-wrap', TOOLS, f.harness, (v) => (f.harness = v as AiTool))}
    {/if}
    {@render field('name', 'Name', f.harness === 'address' ? 'My server' : 'Claude school')}
    {#if f.harness === 'address'}
      {@render field('url', 'Address', 'https://example.com/v1', 'url')}
      {@render field('key', 'Key (optional)', 'Only if the server asks for one', 'password')}
      <p class="se-help">A key stays on this Mac. It only answers: it cannot change files or run commands.</p>
    {:else if f.harness === 'claude'}
      {@render radios('account', 'Account', 'se-seg se-wrap', [['own', "This Mac's sign-in"], ['token', 'Token file'], ['folder', 'Config folder']], f.account, (v) => (f.account = v as ProfileForm['account']))}
      {#if f.account === 'token'}
        {@render field('path', 'Token file', '~/.config/claude/token')}
      {:else if f.account === 'folder'}
        {@render field('path', 'Config folder', '~/.claude-second')}
      {/if}
      {#if f.account !== 'own'}<p class="se-help">A second Claude account. Lemnos keeps only where it is, never what is in it.</p>{/if}
    {/if}
    <div class="se-actions">
      <button type="submit" class="se-btn se-main" aria-disabled={saving || undefined}>{f.harness === 'address' ? 'Add address' : 'Add profile'}</button>
      <button type="button" class="se-btn" onclick={cancel}>Cancel</button>
    </div>
  </form>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div bind:this={root} oncontextmenu={context}>
  {#if !model.ai}
    <p class="se-note" role="status">Reading your profiles</p>
  {:else if phone}
    <section class="se-group" class:se-lit={lit === 'default' || lit === 'ais'} data-row="default">
      {#each all as c (c.id)}
        <button class="se-row se-tap" data-act="profile" data-k="profile-{c.id}" aria-haspopup="dialog" onclick={() => (chosen = c.id)}>
          <span class="se-txt"><span class="se-name">{c.name}</span><span class="se-help se-one">{accountLine(c.target, c.account)}{modelOf(c) ? `, ${modelName(modelOf(c))}` : ''}</span></span>
          {#if c.isDefault}<span class="se-isdef">Default</span>{/if}
        </button>
      {:else}
        <p class="se-note">No profiles yet. Add one to start a chat.</p>
      {/each}
      {#if !form}
        <button class="se-row se-tap" data-act="add" data-k="add" onclick={() => start('claude')}><span class="se-name">Add a profile</span></button>
        <button class="se-row se-tap" data-act="add-own" data-k="add-own" onclick={() => start('address')}><span class="se-name">Add your own address</span></button>
      {/if}
    </section>
    {#if form}<section class="se-group" data-row="add">{@render theForm()}</section>{/if}
  {:else}
    <div data-row="default" class={lit === 'default' || lit === 'ais' ? 'se-lit' : ''}>
      {#each byTool as g (g.name)}
        <section class="se-group">
          <h2>{g.name}</h2>
          <div class="se-card">
            {#each g.list as c (c.id)}
              <div class="se-row" data-prof={c.id}>
                <div class="se-txt"><span class="se-name">{c.name}</span><span class="se-help">{accountLine(c.target, c.account)}{@render status(c)}</span></div>
                {#if c.target.kind === 'tool' && modelsOf(c).length > CHIPS}
                  <button class="se-btn se-model" data-k="model-{c.id}" aria-label="Default model for {c.name}: {modelName(modelOf(c))}" aria-haspopup="dialog" title={modelOf(c)} onclick={() => (picking = c.id)}>
                    <span>{modelName(modelOf(c))}</span><svg class="se-ic" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 10l5 5 5-5" /></svg>
                  </button>
                {:else if c.target.kind === 'tool' && modelsOf(c).length}
                  {@render radios(`model-${c.id}`, `Default model for ${c.name}`, 'se-seg se-wrap', modelsOf(c).map((m) => [m, modelName(m)]), modelOf(c), (m) => void save(c, { model: m }))}
                {/if}
                <span class="se-tail">
                <button class="se-btn" data-k="test-{c.id}" aria-label="Test {c.name}" aria-disabled={testing[c.id] || undefined} onclick={() => test(c)}>{testing[c.id] ? 'Testing' : 'Test'}</button>
                <span class="se-mk">
                  {#if c.isDefault}<span class="se-isdef">Default</span>{:else}<button class="se-btn" aria-label="Make {c.name} the default" onclick={() => makeDefault(c)}>Make default</button>{/if}
                </span>
                <button class="se-more" data-k="more-{c.id}" aria-label="More for {c.name}" aria-haspopup="menu" onclick={(e) => more(e, c)}>⋯</button>
                </span>
              </div>
            {/each}
          </div>
        </section>
      {:else}
        <p class="se-lead">No profiles yet. Add one to start a chat.</p>
      {/each}
    </div>
    <section class="se-group" class:se-lit={lit === 'add'} data-row="add">
      {#if form}
        {@render theForm()}
      {:else}
        <div class="se-actions">
          <button class="se-btn" data-k="add" onclick={() => start('claude')}>Add a profile</button>
          <button class="se-btn" data-k="add-own" onclick={() => start('address')}>Add your own address</button>
        </div>
      {/if}
    </section>
  {/if}
</div>

{#if menu.open}<Menu {...menu.open} onclose={menu.close} />{/if}
{#if sheeted}
  {@const c = sheeted}
  <Sheet title={c.name} {phone} onclose={() => (chosen = null)}>
    <!-- Each acts before it closes the sheet: `c` is gone with it. -->
    <div class="se-sheet se-prof">
      {#if c.target.kind === 'tool' && modelsOf(c).length > CHIPS}
        <button class="se-btn se-wide" aria-haspopup="dialog" onclick={() => { picking = c.id; chosen = null; }}>Model: {modelName(modelOf(c))}</button>
      {:else if c.target.kind === 'tool' && modelsOf(c).length}
        {@render radios('pm', `Model for ${c.name}`, 'se-radios', modelsOf(c).map((m) => [m, modelName(m)]), modelOf(c), (m) => void save(c, { model: m }))}
      {/if}
      <button class="se-btn se-wide" disabled={c.isDefault} onclick={() => { void makeDefault(c); chosen = null; }}>{c.isDefault ? 'This is the default' : 'Make default'}</button>
      <button class="se-btn se-wide" aria-disabled={testing[c.id] || undefined} onclick={() => test(c)}>{testing[c.id] ? 'Testing' : c.status.state === 'working' ? 'Works' : 'Test'}</button>
      {#if c.status.state === 'failed'}<p class="se-bad" role="alert">{c.status.reason}</p>{/if}
      <button class="se-btn se-wide" onclick={() => { renaming = c.id; chosen = null; }}>Rename</button>
      <button class="se-btn se-wide se-danger" onclick={() => { askRemove(c); chosen = null; }}>Remove</button>
    </div>
  </Sheet>
{/if}
{#if picked}
  {@const c = picked}
  <Sheet title="Model for {c.name}" {phone} onclose={() => (picking = null)}>
    <ModelList models={modelsOf(c)} value={modelOf(c)} onpick={(m) => { void save(c, { model: m }); picking = null; }} />
  </Sheet>
{/if}
{#if renamed}
  <RenameSheet title="Rename profile" {phone} name={renamed.name} taken={all.filter((c) => c.id !== renamed.id).map((c) => c.name)} onclose={() => (renaming = null)} onsave={(name) => void save(renamed, { name })} />
{/if}
