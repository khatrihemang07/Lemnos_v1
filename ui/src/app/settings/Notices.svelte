<!-- This device's own switch first, then what every device is told. -->
<script lang="ts">
  import { clock } from '../lib/words';
  import type { Model } from './model.svelte';
  import Switch from './Switch.svelte';

  let { model, phone, lit, away }: { model: Model; phone: boolean; lit: string | null; away: boolean } = $props();
  const controls = $derived(model.client.notices);
  const mac = $derived(model.client.device().kind === 'mac');
  const noun = $derived(mac ? 'Mac' : 'phone');
  const status = $derived(model.notices);
  const s = $derived(model.settings!);

  const open = (background: boolean) => void model.attempt(() => controls!.openSettings(background));
  const paused = $derived.by(() => {
    if (!status?.pausedSeconds || !status.pausedAt) return '';
    const n = Math.max(1, Math.round(status.pausedSeconds / 60));
    return `This phone paused Lemnos for ${n} minute${n === 1 ? '' : 's'}, last at ${clock(status.pausedAt)}.`;
  });
  const allow = () =>
    void model
      .attempt(() => controls!.askExemption())
      .then(() => model.setNotices());
</script>

{#snippet held(text: string, button: string, run: () => void)}
  <p class="se-note se-held" role="status">{text}</p>
  <button class="se-btn" onclick={run}>{button}</button>
{/snippet}

{#if !controls}
  <p class="se-note">Notices are for the Mac and phone apps. Turn them on there.</p>
{:else}
  <section class="se-group">
    <h2>This {noun}</h2>
    {#if status}
      <div class="se-card">
        <Switch {phone} id="notices" name="Notifications on this {noun}" help={mac ? 'Tells you when a task ends while you are looking elsewhere' : 'While on, a small “Listening for your Mac” notice stays up, and it uses some battery'} lit={lit === 'notices'} checked={status.on} onchange={(on) => void model.setNotices(on)} />
      </div>
      {#if status.permission === 'denied'}
        {@render held(mac ? 'The system holds notices back. Allow them in System Settings, under Notifications, then Lemnos.' : 'The system holds notices back. Allow them in your phone’s settings, under Lemnos, then Notifications.', 'Open notification settings', () => open(false))}
      {:else if status.permission === 'unavailable'}
        <p class="se-note" role="status">This copy of Lemnos cannot show notices.</p>
      {:else if status.on && status.permission === 'prompt'}
        {@render held('Waiting for you to allow notices.', 'Ask again', () => void model.setNotices(true))}
      {/if}
      {#if status.restricted}
        {@render held('The system holds notices back while Lemnos is not in front. Allow it to run in the background, under Battery.', 'Open app settings', () => open(true))}
      {/if}
      {#if status.on && !mac}
        {#if paused}<p class="se-note">{paused}</p>{/if}
        {#if status.exempt}
          <p class="se-note">This phone lets Lemnos run in the background. Some phones still pause apps and have a setting of their own for it.</p>
        {:else}
          {@render held('This phone may pause Lemnos while its screen is off, so news can come late.', 'Let Lemnos run in the background', allow)}
        {/if}
      {/if}
    {/if}
  </section>
  <fieldset class="se-off" disabled={away}>
    <section class="se-group">
      <h2>Tell me</h2>
      <p class="se-note se-every">What to tell and the quiet hours apply on every device.</p>
      <div class="se-card">
        <Switch {phone} id="notifyDone" name="When a task is done" lit={lit === 'notifyDone'} checked={s.notifyDone} onchange={(v) => void model.set({ notifyDone: v })} />
        <Switch {phone} id="notifyNeeds" name="When a task needs you" help="It has a question or cannot go on" lit={lit === 'notifyNeeds'} checked={s.notifyNeeds} onchange={(v) => void model.set({ notifyNeeds: v })} />
        <Switch {phone} id="notifyFailed" name="When a task fails" lit={lit === 'notifyFailed'} checked={s.notifyFailed} onchange={(v) => void model.set({ notifyFailed: v })} />
      </div>
    </section>
    <section class="se-group">
      <h2>Quiet hours</h2>
      <div class="se-card">
        <Switch {phone} id="quiet" name="Quiet hours" help="No sounds or notices in this time" lit={lit === 'quiet'} checked={s.quietHours} onchange={(v) => void model.set({ quietHours: v })} />
        {#if s.quietHours}
          {#each [['quietFrom', 'From'], ['quietTo', 'Until']] as const as [k, label] (k)}
            <div class="se-row"><div class="se-txt"><span class="se-name" id="se-l-{k}">{label}</span></div><input class="se-time" type="time" value={s[k]} aria-labelledby="se-l-{k}" onchange={(e) => e.currentTarget.value && void model.set({ [k]: e.currentTarget.value })} /></div>
          {/each}
        {/if}
      </div>
    </section>
  </fieldset>
{/if}
