<!-- A phone row: tap opens, a long press gives its actions, a swipe archives or marks. -->
<script lang="ts">
  import { busy } from '../lib/actions';
  import type { ChatRow } from '../lib/contract';
  import Icon from '../frame/Icon.svelte';
  import { haptic } from '../lib/host';
  import { useShell } from '../lib/shell.svelte';
  import { plain } from '../lib/words';
  import { rowWords } from './model';

  let { chat, gap = false, latest = false }: { chat: ChatRow; gap?: boolean; latest?: boolean } = $props();
  const shell = useShell();
  const w = $derived(rowWords(chat, shell.store.now, shell.away));
  // Home says the state; the chat list may say the latest words instead of a plain "Done".
  const second = $derived(latest && w.text === 'Done' ? plain(chat.latest) || 'Done' : w.text);
  const meta = $derived(chat.state === 'working' && !shell.away ? w.when : chat.pinned ? 'Pinned' : w.when);
  const FAR = 96;
  let dx = $state(0);
  let start: { x: number; y: number } | null = null;
  let axis = '';
  let swallow = false;
  let pressed = $state(false);
  let hold: ReturnType<typeof setTimeout>;
  const actions = () => shell.show(shell.items(chat, false), 0, 0, chat.title);

  function down(e: PointerEvent) {
    if (!e.isPrimary || e.button) return;
    start = { x: e.clientX, y: e.clientY };
    axis = '';
    swallow = false;
    pressed = true;
    hold = setTimeout(() => {
      swallow = true;
      pressed = false;
      start = null;
      haptic('tick');
      actions();
    }, 420);
  }
  function move(e: PointerEvent) {
    if (!start) return;
    const x = e.clientX - start.x;
    const y = e.clientY - start.y;
    if (!axis) {
      if (Math.hypot(x, y) < 10) return;
      clearTimeout(hold);
      pressed = false;
      if (Math.abs(x) <= Math.abs(y) || shell.away) {
        start = null;
        return;
      }
      axis = 'x';
      swallow = true;
      (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    }
    const to = busy(chat) ? Math.max(0, x) : x;
    const a = Math.abs(to);
    if (a >= FAR !== Math.abs(dx) >= FAR) haptic('tick');
    dx = Math.sign(to) * (a <= FAR ? a : FAR + (a - FAR) * 0.35);
  }
  function up(e: PointerEvent) {
    clearTimeout(hold);
    pressed = false;
    if (start && axis && e.type === 'pointerup') {
      const far = e.clientX - start.x;
      if (far <= -FAR && !busy(chat)) {
        const item = shell.items(chat, false).find((i) => i !== '-' && i.label === 'Archive');
        if (item && item !== '-') item.run?.();
        haptic('done');
      } else if (far >= FAR) void shell.run('read', { chat: chat.id, on: chat.unread });
    }
    start = null;
    dx = 0;
  }
  function click() {
    if (!swallow) shell.open(chat.id);
    swallow = false;
  }
</script>

<div class="sw" class:gap>
  {#if dx}
    <div class="under" class:left={dx < 0} class:armed={Math.abs(dx) >= FAR}>
      {#if dx < 0}Archive <Icon name="box" />{:else}<Icon name="check" /> {chat.unread ? 'Read' : 'Unread'}{/if}
    </div>
  {/if}
  <button
    class="row"
    class:on={pressed}
    class:moving={!!dx}
    data-chat={chat.id}
    style={dx ? `transform: translateX(${dx}px)` : ''}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onclick={click}
    oncontextmenu={(e) => { e.preventDefault(); e.stopPropagation(); clearTimeout(hold); if (!shell.menu) { swallow = true; actions(); } }}
  >
    <span class="txt"><b>{chat.title}</b><span class={w.tone}>{second}</span></span>
    <span class="meta">{meta}</span>
  </button>
</div>

<style>
  .sw { position: relative; overflow: hidden; touch-action: pan-y; }
  .gap { margin-top: 16px; }
  .under { position: absolute; inset: 0; display: flex; align-items: center; gap: 8px; padding: 0 24px; font-weight: 600; background: var(--raised); color: var(--l2); }
  .under.left { justify-content: flex-end; }
  .under.armed { background: var(--lamp); color: var(--lamp-ink); }
  .row { position: relative; display: flex; align-items: center; gap: 12px; width: 100%; min-height: 72px; padding: 12px 20px; background: var(--ground); user-select: none; -webkit-user-select: none; -webkit-touch-callout: none; touch-action: pan-y; transition: transform 200ms ease-out; }
  .moving { transition: none; }
  .row::after { content: ''; position: absolute; inset: 0 12px; border-radius: 12px; background: var(--l1); opacity: 0; pointer-events: none; transition: opacity 200ms; }
  .row.on::after { opacity: .08; transition-duration: 60ms; }
  .txt { flex: 1; display: block; }
  .txt b, .txt span { display: block; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .txt b { font-size: 16px; font-weight: 500; line-height: 1.5; color: var(--l1); }
  .txt span { font-size: 14px; line-height: 1.43; color: var(--l3); }
  .txt span.work { color: var(--lamp); }
  .txt span.need { color: var(--need); }
  .txt span.good { color: var(--good); }
  .meta { align-self: flex-start; font-size: 13px; color: var(--l3); padding-top: 4px; }
</style>
