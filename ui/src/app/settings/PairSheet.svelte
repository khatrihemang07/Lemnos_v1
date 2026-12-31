<!-- A code for a new device. It works once, for two minutes. -->
<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Sheet from '../activity/Sheet.svelte';
  import type { DeviceKind } from './engine';
  import { countdown } from './logic';
  import type { Model } from './model.svelte';
  import { browserProblem } from './words';

  let { model, phone, onclose }: { model: Model; phone: boolean; onclose: () => void } = $props();
  let kind = $state<DeviceKind>('android');
  let left = $state(0);
  let busy = $state(true);
  let failed = $state(false);
  let asked = 0;
  /** The devices paired when the sheet opened, by id; null until they have been read. */
  let known = untrack(() => model.devices?.devices.map((d) => d.id) ?? null);

  const code = $derived(model.devices?.pairing?.kind === kind ? model.devices.pairing : null);
  const problem = $derived(kind === 'browser' && model.devices ? browserProblem(model.devices.browser) : null);

  async function start() {
    const mine = ++asked;
    busy = true;
    failed = false;
    left = 0;
    if (problem) return void (busy = false);
    try {
      const view = await model.engine.call('device_pair_start', { kind });
      if (mine !== asked) return;
      model.devices = view;
      left = Math.min(120, view.pairing?.secondsLeft ?? 0);
    } catch {
      if (mine === asked) failed = true;
    }
    busy = false;
  }
  function pick(next: DeviceKind) {
    kind = next;
    void start();
  }
  async function turnOn() {
    await model.attempt(async () => {
      model.devices = await model.engine.call('browser_access_set', { enabled: true });
    });
    void start();
  }

  // A device that was not there before has paired: the sheet is done.
  $effect(() => {
    const devices = model.devices?.devices;
    if (!devices) return;
    known ??= devices.map((d) => d.id);
    const added = devices.find((d) => !known!.includes(d.id));
    if (added) {
      model.toast(`${added.name} paired`);
      onclose();
    }
  });

  onMount(() => {
    void start();
    const timer = setInterval(() => (left = Math.max(0, left - 1)), 1000);
    return () => {
      clearInterval(timer);
      asked += 1;
      void model.engine.call('device_pair_cancel', null).then((v) => (model.devices = v), () => {});
    };
  });
</script>

<Sheet title="Pair a device" {phone} {onclose}>
  <div class="se-sheet se-pair">
    <fieldset class="se-seg">
      <legend class="se-sr">Device</legend>
      <label><input type="radio" name="kind" checked={kind === 'android'} onchange={() => pick('android')} /><span>Android phone</span></label>
      <label><input type="radio" name="kind" checked={kind === 'browser'} onchange={() => pick('browser')} /><span>Browser</span></label>
    </fieldset>
    {#if problem}
      <p class="se-failed" role="status">{problem}</p>
      <button class="se-btn se-wide" onclick={turnOn}>{model.devices?.browser.enabled ? 'Try again' : 'Turn on browser access'}</button>
    {:else}
      <ol>
        {#if kind === 'android'}
          <li>Open Lemnos on your phone.</li><li>Tap Scan the code and point it at this one.</li><li>Or tap Type it instead, and enter the address and digits below.</li>
        {:else}
          <li>Open the address in the other browser.</li><li>Type the digits, or scan this code.</li>
        {/if}
      </ol>
      {#if failed}
        <p class="se-failed" role="alert">Could not make a code.</p>
      {:else if code && left > 0}
        <div class="se-qr"><svg viewBox="-2 -2 {code.qrSize + 4} {code.qrSize + 4}" shape-rendering="crispEdges" role="img" aria-label="Square code for pairing"><path d={code.qr} fill-rule="evenodd" /></svg></div>
        <p class="se-digits">{code.code.replace(/^(\d{4})(\d{4})$/, '$1 $2')}</p>
        <p class="se-address">{code.address}</p>
      {/if}
      <p class="se-left">{busy ? 'Preparing a code' : failed ? '' : countdown(left)}</p>
      <button class="se-btn se-wide" onclick={start}>New code</button>
    {/if}
    <p class="se-note">A paired device can do everything this Mac can, until you remove it.</p>
  </div>
</Sheet>
