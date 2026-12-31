// When the Mac's window has room for the rail beside a list and its detail. The list's own width
// is tokens.css; the smallest window (720px) holds both columns with the dock.
import type { TextSize } from '../settings/engine';

export const LIST_MIN = 220;
/** What the detail needs at the default text size. */
export const DETAIL_MIN = 400;
export const TEXT: Record<TextSize, number> = { small: 0.875, default: 1, large: 1.125 };
const RAIL = 168;
const GAP = 40;

export function detailWidth(width: number, rail: boolean): number {
  const margin = Math.max(24, Math.min(72, width * 0.04));
  return Math.min(1520, width - (rail ? RAIL : 0) - 2 * margin) - LIST_MIN - GAP;
}

/** Too narrow for a heading and its tools on one line: the tools move below it. */
export const tight = (width: number, rail: boolean): boolean => detailWidth(width, rail) < 700;

export const railFits = (width: number, text: TextSize): boolean =>
  detailWidth(width, true) >= DETAIL_MIN * TEXT[text];
