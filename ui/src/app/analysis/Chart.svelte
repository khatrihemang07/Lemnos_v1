<!-- Cost by day, stacked by AI. A day is picked by press, arrows, or a sideways drag. -->
<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { dayName, HARNESS_NAMES, usd } from '../activity/format';
  import type { Harness } from '../lib/contract';
  import { COLOR, type Day, dayLabel, dayTime, niceScale, ORDER, total } from './logic';

  let {
    days,
    picked,
    phone,
    estimated,
    now,
    onpick,
  }: {
    days: Day[];
    picked: string | null;
    phone: boolean;
    estimated: boolean;
    now: number;
    onpick: (day: string | null) => void;
  } = $props();

  let box = $state<HTMLDivElement>();
  let scroll = $state<HTMLDivElement>();
  let plot = $state<SVGSVGElement>();
  let width = $state(600);
  let grow = $state(true);
  let drag: { x: number; y: number; on: boolean } | null = null;
  let swallow = false;

  const AXIS = 40;
  const T = 10;
  const n = $derived(days.length);
  const height = $derived(phone ? 220 : 180);
  const B = $derived(phone ? 40 : 34);
  const wide = $derived(phone && n > 7);
  const plotW = $derived(wide ? n * 40 : Math.max(60, width - AXIS));
  const slot = $derived(plotW / n);
  const bw = $derived(Math.max(4, Math.min(slot - (phone ? 6 : n > 7 ? 5 : 16), 56)));
  const H = $derived(height - T - B);
  const scale = $derived(niceScale(Math.max(0, ...days.map(total))));
  const y = $derived((v: number) => T + H - (v / scale.top) * H);
  const ticks = $derived.by(() => {
    const out: number[] = [];
    for (let v = 0; v <= scale.top + 1e-9; v += scale.step) out.push(v);
    return out;
  });
  const every = $derived(wide || slot >= 34 ? 1 : Math.ceil(38 / slot));

  const bars = $derived(
    days.map((d, i) => {
      const x = i * slot + (slot - bw) / 2;
      const parts = ORDER.filter((h) => (d.byHarness[h] ?? 0) > 0);
      let base = T + H;
      const segments = parts.map((h: Harness, j) => {
        const full = ((d.byHarness[h] ?? 0) / scale.top) * H;
        const gap = j ? 2 : 0;
        const hh = Math.max(1, full - gap);
        const yy = base - gap - hh;
        const r = j === parts.length - 1 ? Math.min(4, hh, bw / 2) : 0;
        base -= full;
        return { h, d: `M${x} ${yy + hh}V${yy + r}q0 ${-r} ${r} ${-r}H${x + bw - r}q${r} 0 ${r} ${r}V${yy + hh}Z` };
      });
      const time = dayTime(d.day);
      const number = String(Number(d.day.slice(8)));
      const month = new Date(time).toLocaleDateString('en-GB', { month: 'short' });
      const on = picked === d.day;
      return {
        ...d,
        cx: i * slot + slot / 2,
        x0: i * slot,
        segments,
        on,
        label: i % every === (n - 1) % every || on,
        top: n <= 7 ? (dayName(time, now) === 'Today' ? 'Today' : new Date(time).toLocaleDateString('en-GB', { weekday: 'short' })) : number,
        under: n <= 7 ? number : i === 0 || d.day.endsWith('-01') ? month : '',
        tab: on || (!picked && i === n - 1) ? 0 : -1,
      };
    }),
  );

  onMount(() => {
    const measure = () => {
      if (box?.clientWidth) width = box.clientWidth;
    };
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(box!);
    const t = setTimeout(() => (grow = false), 300);
    return () => {
      ro.disconnect();
      clearTimeout(t);
    };
  });
  // A chart that scrolls opens on today.
  $effect(() => {
    void [n, wide];
    void tick().then(() => {
      if (scroll && wide) scroll.scrollLeft = scroll.scrollWidth;
    });
  });

  async function pickByKey(day: string | null) {
    onpick(day);
    await tick();
    if (!day) return;
    const g = box?.querySelector<SVGGElement>(`[data-day="${day}"]`);
    g?.focus({ preventScroll: true });
    g?.scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
  }
  function onkeydown(e: KeyboardEvent, i: number) {
    const to = ({ ArrowLeft: i - 1, ArrowRight: i + 1, Home: 0, End: n - 1 } as Record<string, number>)[e.key];
    if (to !== undefined) {
      e.preventDefault();
      e.stopPropagation();
      void pickByKey(days[Math.max(0, Math.min(n - 1, to))]!.day);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void pickByKey(days[i]!.day);
    } else if (e.key === 'Escape' && picked) {
      e.preventDefault();
      e.stopPropagation();
      void pickByKey(null);
    }
  }
  function dayAt(x: number) {
    const r = plot!.getBoundingClientRect();
    return days[Math.max(0, Math.min(n - 1, Math.floor(((x - r.left) / r.width) * n)))]!.day;
  }
  // Scrubbing only where the chart does not itself scroll; up and down stays the page's.
  function down(e: PointerEvent) {
    swallow = false;
    drag = (phone || e.pointerType === 'touch') && !wide ? { x: e.clientX, y: e.clientY, on: false } : null;
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = Math.abs(e.clientX - drag.x);
    const dy = Math.abs(e.clientY - drag.y);
    if (!drag.on) {
      if (Math.max(dx, dy) < 10) return;
      if (dy >= dx) {
        drag = null;
        return;
      }
      drag.on = true;
      plot?.setPointerCapture?.(e.pointerId);
    }
    onpick(dayAt(e.clientX));
  }
  function up() {
    if (drag?.on) {
      swallow = true;
      setTimeout(() => (swallow = false), 0);
    }
    drag = null;
  }
</script>

<div class="an-chart" bind:this={box}>
  <svg class="an-axis" width={AXIS} {height} aria-hidden="true">
    {#each ticks as v}<text x={phone ? AXIS - 6 : 0} y={y(v) + 4.5}>${v.toFixed(scale.step % 1 ? 2 : 0)}</text>{/each}
  </svg>
  <div class="an-scroll" class:an-wide={wide} bind:this={scroll}>
    <svg class="an-plot" bind:this={plot} width={plotW} {height} role="group" aria-label="Cost by day. Arrow keys move between days." onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => (drag = null)}>
      {#each ticks as v}<line class="an-grid" x1="0" x2={plotW} y1={y(v)} y2={y(v)} />{/each}
      {#each bars as b, i (b.day)}
        <g class="an-day" class:an-on={b.on} class:an-off={!b.on && !!picked} role="button" data-day={b.day} tabindex={b.tab} aria-pressed={b.on} aria-label={dayLabel(b, estimated, now)} onclick={() => !swallow && onpick(b.day)} onkeydown={(e) => onkeydown(e, i)}>
          <rect class="an-hit" x={b.x0} y="0" width={slot} {height} />
          <g class:an-grow={grow} style="transform-origin:0 {T + H}px">
            {#each b.segments as s (s.h)}<path style="fill:var({COLOR[s.h]})" d={s.d}><title>{HARNESS_NAMES[s.h]} {usd(b.byHarness[s.h] ?? 0)}</title></path>{/each}
          </g>
          {#if b.label}
            <text class="an-x" x={b.cx} y={T + H + 17}>{b.top}</text>
            {#if b.under}<text class="an-x an-x2" x={b.cx} y={T + H + (phone ? 33 : 31)}>{b.under}</text>{/if}
          {/if}
        </g>
      {/each}
    </svg>
  </div>
</div>
