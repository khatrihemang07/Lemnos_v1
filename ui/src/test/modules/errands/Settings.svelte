<!-- A switch of its own, rows that lead to subpages, and an import that waits on the page. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import Switch from '../../../lib/design/Switch.svelte';
  import LinkRow from '../../../settings/LinkRow.svelte';
  import Row from '../../../settings/Row.svelte';
  import { modulePane } from '../../../shell/settings-index';
  import { useApp } from '../../../shell/store.svelte';
  import { type ErrandsData, PARTS } from '.';

  let { subpage, rest }: { subpage: string | null; rest?: Snippet } = $props();
  const app = useApp();
  const data = $derived(app.moduleData('errands') as ErrandsData);
  const off = $derived(app.offline || app.locked('errands'));

  async function change(name: string) {
    await app.attempt(async () => {
      await app.quietly('errands', name, null);
      await app.refresh();
    });
  }
  async function chosen() {
    await change('import');
    app.settingsPane = modulePane('errands');
  }
</script>

{#if !data.list || !data.profile}
  <p class="sub" role="status">Reading</p>
  {#if !subpage}{@render rest?.()}{/if}
{:else if subpage}
  {@const [name, line] = PARTS[subpage as keyof typeof PARTS]}
  <div class="group" data-set={name}>
    <h3 class="sr">{name}</h3>
    <p class="sub">{line}</p>
  </div>
  {#if subpage === 'profile'}
    <input class="sr" type="file" tabindex="-1" aria-label="Profile file" onchange={chosen} />
  {/if}
{:else}
  <div class="group">
    <Row name="Pause applying" help="Nothing is applied while this is on." quiet>
      {#snippet control()}
        <Switch label="Pause applying" checked={data.list!.paused} disabled={off} onchange={(on) => change(on ? 'pause' : 'resume')} />
      {/snippet}
    </Row>
  </div>
  {@render rest?.()}
  {#if data.profile.waiting}
    <section aria-label="Imported profile">{data.profile.waiting}</section>
  {/if}
  <div class="group">
    {#each Object.entries(PARTS) as [part, [name]] (part)}
      <LinkRow to={modulePane('errands', part)} {name} summary={part === 'profile' ? `${data.profile.facts} facts` : 'None yet'} />
    {/each}
  </div>
{/if}
