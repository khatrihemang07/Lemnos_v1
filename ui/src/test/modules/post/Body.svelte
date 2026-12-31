<script lang="ts">
  import type { BodyHost, ItemRead } from '../../../lib/modules/types';
  import { grow } from '../../../shell/grow';
  import type { Thread } from '../../fake-post';

  let { host, read, reply }: { host: BodyHost; read: ItemRead<Thread>; reply: boolean } = $props();
  const id = $derived(read.value?.id ?? '');
  const field = $derived(`reply-${id}`);
  const key = $derived(`post:reply:${id}`);
</script>

{#if read.value}
  <p>{read.value.text}</p>
  {#if reply}
    <div class="compose">
      <label class="label" for={field}>Your reply</label>
      <textarea
        class="field"
        rows="3"
        id={field}
        value={host.draft(key) ?? ''}
        use:grow={host.draft(key) ?? ''}
        aria-invalid={host.problem?.field === field || undefined}
        oninput={(e) => {
          host.setDraft(key, e.currentTarget.value || undefined);
          host.clearProblem();
        }}
      ></textarea>
      {#if host.problem?.field === field}<div class="err" role="alert" data-problem>{host.problem.message}</div>{/if}
    </div>
  {/if}
{:else if read.state === 'loading'}
  <p class="sub" role="status">Reading</p>
{:else}
  <p class="sub" role="status">That post is not in the saved copy.</p>
{/if}
