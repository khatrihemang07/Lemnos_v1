<!-- Connect to your Mac: what a phone or browser that is not connected shows instead of Home. -->
<script lang="ts">
  import { tick } from 'svelte';
  import { haptic } from '../lib/host';
  import type { Session } from '../lib/session.svelte';

  let { session }: { session: Session } = $props();
  const pair = $derived(session.link.pair);
  const web = $derived(session.info.platform === 'web');
  const from = $derived(session.info.engineName ?? 'your Mac');
  const STEPS = ['Open Lemnos on your Mac', 'Go to Settings, then Devices', 'Choose Pair a device', 'Scan the code it shows'];

  let typing = $state(false);
  let address = $state('');
  let code = $state('');
  let busy = $state<'scan' | 'code' | null>(null);
  /** What went wrong, and which field it is about. */
  let problem = $state.raw<{ text: string; field: 'address' | 'code' | null } | null>(null);
  let fields = $state<Record<string, HTMLInputElement>>({});
  const failed = $derived(problem ?? (session.pairFailed ? { text: session.pairFailed, field: 'code' as const } : null));

  function refuse(text: string, field: 'address' | 'code' | null) {
    problem = { text, field };
    if (field) fields[field]?.focus();
  }
  async function run(how: 'scan' | 'code', connect: () => Promise<unknown>) {
    busy = how;
    problem = null;
    session.pairFailed = '';
    try {
      await session.pair(connect);
      haptic('done');
    } catch (error) {
      refuse(error instanceof Error ? error.message : 'Something went wrong.', how === 'code' ? 'code' : null);
    }
    busy = null;
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !pair) return;
    const digits = code.replace(/[\s-]/g, '');
    if (!web && !address.trim()) return refuse('Enter the address shown on your Mac.', 'address');
    if (!/^\d{8}$/.test(digits)) return refuse('The code has 8 digits.', 'code');
    void run('code', () => pair.code(web ? null : address.trim(), digits));
  }
  async function toggle() {
    typing = !typing;
    problem = null;
    await tick();
    if (typing) fields.address?.focus();
  }
</script>

{#snippet typed()}
  <form novalidate onsubmit={submit}>
    {#if !web}
      <label for="c-address">Address</label>
      <input id="c-address" autocapitalize="off" autocomplete="off" spellcheck="false" placeholder="sams-macbook.local" bind:value={address} bind:this={fields.address} aria-invalid={failed?.field === 'address' || undefined} />
    {/if}
    <label for="c-code">Code</label>
    <input id="c-code" inputmode="numeric" autocomplete="off" placeholder="8 digits" bind:value={code} bind:this={fields.code} aria-invalid={failed?.field === 'code' || undefined} />
    {#if failed}<p class="err" role="alert">{failed.text}</p>{/if}
    <button type="submit" class="go" disabled={busy !== null}>{busy === 'code' ? 'Connecting' : 'Connect'}</button>
  </form>
{/snippet}

<h1>Connect to your Mac</h1>
{#if session.info.removed}
  <p role="status">This device was removed from {from}.{web ? '' : ' Its saved copy has been erased.'}{session.erasedUnsent ? ' What was not yet sent was erased too.' : ''}</p>
{/if}
{#if web}
  <p>On your Mac, open Lemnos, then Settings, Devices, Pair a device. Scan the code with the camera, or type its 8 digits here.</p>
  {@render typed()}
{:else}
  <p>Lemnos runs on your Mac, which holds your data and does the work.</p>
  <ol>
    {#each STEPS as step, i (step)}<li><i aria-hidden="true">{i + 1}</i><span>{step}</span></li>{/each}
  </ol>
  <button type="button" class="go" disabled={busy !== null} onclick={() => pair && run('scan', () => pair.scan())}>{busy === 'scan' ? 'Connecting' : 'Scan the code'}</button>
  <button type="button" class="quiet" aria-expanded={typing} onclick={toggle}>{typing ? 'Hide typing' : 'Type it instead'}</button>
  {#if session.connecting && session.info.role === 'samples'}
    <button type="button" class="quiet" onclick={() => { session.connecting = false; void session.retry(); }}>Keep using samples</button>
  {/if}
  {#if typing}{@render typed()}{:else if failed}<p class="err" role="alert">{failed.text}</p>{/if}
{/if}

<style>
  p, ol, form, .go { margin-top: 16px; }
  p { max-width: 70ch; }
  ol { list-style: none; padding: 0; }
  li { display: flex; gap: 16px; align-items: center; min-height: 48px; font-size: 16px; color: var(--l1); }
  li i { font-style: normal; width: 24px; height: 24px; border-radius: 12px; background: var(--plane); display: grid; place-items: center; font-size: 13px; color: var(--l3); flex: none; }
  .go { display: flex; align-items: center; justify-content: center; width: 100%; height: 48px; border-radius: 24px; background: var(--lamp); color: var(--lamp-ink); font-weight: 600; font-size: 16px; }
  .go:disabled { opacity: .45; }
  .quiet { display: block; width: 100%; min-height: 48px; text-align: center; color: var(--l2); font-weight: 600; margin-top: 8px; border-radius: 24px; }
  form { display: grid; gap: 8px; }
  label { font-size: 13px; color: var(--l3); margin-top: 8px; }
  input { width: 100%; height: 48px; padding: 0 16px; border-radius: var(--r2); background: var(--plane); box-shadow: inset 0 0 0 1px var(--edge); color: var(--l1); font-size: 16px; }
  input:focus { box-shadow: inset 0 0 0 1px var(--lamp); }
  input[aria-invalid] { box-shadow: inset 0 0 0 1px var(--need); }
  .err { color: var(--need); }
</style>
