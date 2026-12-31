<!-- The files the harness reported. A diff is shown only where it gave one. -->
<script lang="ts">
  import type { FileChange } from '../lib/contract';
  import Icon from '../frame/Icon.svelte';
  import { useShell } from '../lib/shell.svelte';

  let { files, run }: { files: FileChange[]; run?: string } = $props();
  const shell = useShell();
  let open = $state<string[]>([]);
  const short = (path: string) => path.split('/').pop() || path;
  const toggle = (path: string) => {
    open = open.includes(path) ? open.filter((p) => p !== path) : [...open, path];
  };
</script>

<div class="chips">
  {#each files as f (f.path)}
    <button
      class={shell.phone ? 'chip' : 'btn file'}
      data-file={f.path}
      data-diff={f.diff ? '1' : undefined}
      title={f.path}
      aria-pressed={f.diff ? open.includes(f.path) : undefined}
      onclick={() => (f.diff ? toggle(f.path) : shell.copy(f.path, 'Path copied'))}
    >
      {#if shell.phone}<Icon name="read" />{/if}
      <span class="name">{short(f.path)}</span>
      {#if f.added !== undefined}<span class="add">+{f.added}</span>{/if}
      {#if f.removed !== undefined}<span class="del">-{f.removed}</span>{/if}
    </button>
  {/each}
</div>
{#each files as f (f.path)}
  {#if f.diff && open.includes(f.path)}
    <div class="diff">
      <div>{f.path}</div>
      {#each f.diff.split('\n') as line, i (i)}
        <div class={line.startsWith('+') ? 'add' : line.startsWith('-') ? 'del' : ''}>{line}</div>
      {/each}
    </div>
  {/if}
{/each}

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; }
  :global(.lm.mac) .file { font-family: var(--mono); font-size: 14px; max-width: 100%; }
  .name { overflow: hidden; text-overflow: ellipsis; }
  .diff { margin: 8px -12px 0; background: var(--plane); border-radius: var(--r1); padding: 8px 0; font: 14px/24px var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .diff div { padding: 0 12px; }
  .diff div.add { background: var(--add-bg); color: inherit; }
  .diff div.del { background: var(--del-bg); color: inherit; }
  .chip { min-height: 48px; display: inline-flex; align-items: center; gap: 8px; padding: 0 16px; border-radius: 24px; background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); font-size: 14px; color: var(--l1); white-space: nowrap; max-width: 100%; }
  .chip[aria-pressed='true'] { background: var(--lit); box-shadow: inset 0 0 0 2px var(--lamp); font-weight: 600; }
  :global(.lm.phone) .chips { margin-top: 12px; }
  :global(.lm.phone) .diff { margin-inline: 0; font-size: 13px; }
</style>
