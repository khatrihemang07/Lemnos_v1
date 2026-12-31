<!-- Stands for the screen until it has been read. -->
<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { ScreenHost } from '../../../lib/modules/types';

  let { children }: { host: ScreenHost; children: Snippet } = $props();
</script>

<div class="fpost">
  <div class="f-list">
    <h1 class="sr">Post</h1>
    <h2>Inbox</h2>
    <button type="button" class="ibtn" disabled>Search</button>
    {@render children()}
  </div>
</div>
