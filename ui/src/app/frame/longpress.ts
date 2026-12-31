// A held finger asks for the menu. iOS sends no contextmenu event of its own, so it is sent
// here, and the menus listen for that one event alone.

/** Just past Android's own, which then comes first and is left to do it. */
const HELD = 600;
const SLACK = 10;
const OWN = 'input, textarea, [contenteditable=true]';

export function longPress(win: Window): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let from = { x: 0, y: 0 };
  let sending = false;
  /** The menu is up: the lift of this finger must not also open what is under it. */
  let gave = false;
  const cancel = () => clearTimeout(timer);

  const down = (e: PointerEvent) => {
    cancel();
    gave = false;
    const target = e.target as Element;
    if (e.pointerType !== 'touch' || !e.isPrimary || target.closest?.(OWN)) return;
    from = { x: e.clientX, y: e.clientY };
    timer = setTimeout(() => {
      const event = new MouseEvent('contextmenu', {
        bubbles: true,
        cancelable: true,
        clientX: from.x,
        clientY: from.y,
      });
      sending = true;
      target.dispatchEvent(event);
      sending = false;
      gave = event.defaultPrevented;
    }, HELD);
  };
  const move = (e: PointerEvent) => {
    if (Math.hypot(e.clientX - from.x, e.clientY - from.y) > SLACK) cancel();
  };
  const menu = (e: Event) => {
    if (sending) return;
    cancel();
    // A second one for the same press.
    if (gave) {
      e.preventDefault();
      e.stopPropagation();
    }
  };
  const click = (e: Event) => {
    if (!gave) return;
    gave = false;
    e.preventDefault();
    e.stopPropagation();
  };

  const listeners: [string, (e: never) => void][] = [
    ['pointerdown', down],
    ['pointermove', move],
    ['pointerup', cancel],
    ['pointercancel', cancel],
    ['scroll', cancel],
    ['contextmenu', menu],
    ['click', click],
  ];
  for (const [type, run] of listeners) win.addEventListener(type, run as EventListener, true);
  return () => {
    cancel();
    for (const [type, run] of listeners) win.removeEventListener(type, run as EventListener, true);
  };
}
