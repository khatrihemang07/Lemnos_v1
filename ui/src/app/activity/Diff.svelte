<script lang="ts">
  import { parseDiff } from './logic';
  import Marked from './Marked.svelte';

  let { diff, q }: { diff: string; q: string } = $props();
</script>

<div class="ac-diff">{#each parseDiff(diff) as l}<span class={l.kind === 'add' ? 'ac-add' : l.kind === 'del' ? 'ac-del' : l.kind === 'hunk' ? 'ac-hunk' : ''}>{l.sign === ' ' ? ' ' : l.sign}<Marked text={l.text} {q} /></span>{/each}</div>
