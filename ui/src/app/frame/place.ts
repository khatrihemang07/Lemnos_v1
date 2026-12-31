/** The window's own buttons on the Mac end above this. */
const TOP = 36;

/** Below the box that asked, or above one that sits low: never over it, never out of the window. */
export function placeList(box: { top: number; bottom: number }, wanted: number, view: number) {
  const full = Math.min(wanted, view * 0.6);
  const below = view - box.bottom - 16;
  const above = box.top - 8 - TOP;
  const down = full <= below || below >= above;
  const height = Math.max(0, Math.min(full, down ? below : above));
  return { top: down ? box.bottom + 8 : box.top - 8 - height, height };
}
