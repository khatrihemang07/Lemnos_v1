<!-- What stands where the app would: connecting, no engine, another version, or no answer. -->
<script lang="ts">
  import type { Session } from '../lib/session.svelte';
  import Pairing from './Pairing.svelte';

  let { session }: { session: Session } = $props();
  /** Said only once it has taken long enough to notice. */
  let slow = $state(false);
  $effect(() => {
    const timer = setTimeout(() => (slow = true), 300);
    return () => clearTimeout(timer);
  });
  const companionWeb = $derived(session.info.platform === 'web' && session.info.role === 'companion');
</script>

<main class="gate">
  <div class="col">
    {#if session.phase === 'connect'}
      <Pairing {session} />
    {:else if session.phase === 'noengine'}
      <h1>This {session.noun} has no engine</h1>
      <p>Lemnos’s engine runs on a Mac, which holds your data and does the work. Connecting this {session.noun} to it is not available here.</p>
    {:else if session.phase === 'outdated'}
      <h1>{session.updateLine('it with your Mac')}</h1>
      <p>The two no longer speak the same way, so nothing can be shown until then.</p>
    {:else if session.phase === 'error'}
      <h1>{companionWeb ? 'Your Mac is not answering' : 'Lemnos could not start'}</h1>
      <p role="alert">{session.error}</p>
      {#if companionWeb}<p>Your Mac must be awake with Lemnos running, and both devices signed in to Tailscale.</p>{/if}
      <button class="go" onclick={() => session.retry()}>Try again</button>
    {:else if slow}
      <p role="status">Reading</p>
    {/if}
  </div>
</main>

<style>
  .gate { position: fixed; inset: 0; overflow-y: auto; padding: var(--safe-top) calc(var(--safe-right) + 20px) calc(var(--safe-bottom) + var(--keyboard) + 24px) calc(var(--safe-left) + 20px); background: var(--ground); }
  .col { max-width: 520px; margin: 0 auto; font-size: 16px; }
  .col :global(h1) { padding-top: 24px; font-size: 28px; line-height: 36px; font-weight: 600; color: var(--l1); }
  .col p { margin-top: 16px; }
  .go { display: flex; align-items: center; justify-content: center; margin-top: 24px; height: 48px; padding: 0 24px; border-radius: 24px; background: var(--lamp); color: var(--lamp-ink); font-weight: 600; }
  @media (min-width: 700px) {
    .gate { padding-left: clamp(24px, 4vw, 72px); padding-right: clamp(24px, 4vw, 72px); }
    .col { margin: 0; }
    .col :global(h1) { padding-top: 44px; }
  }
</style>
