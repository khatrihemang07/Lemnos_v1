// The work line's words, made from the steps' own labels.
import type { RunRow, Step } from '../lib/contract';
import { steps as counted, duration } from '../lib/words';

/** What the person stopped did not fail: the step a stop ended says so. */
export const stopped = (run: RunRow | undefined, s: Step): boolean =>
  run?.outcome === 'stopped' &&
  s.state === 'failed' &&
  !!run.ended &&
  (s.ended ?? run.ended) >= run.ended - 2000;

const bad = (s: Step) => s.state === 'failed' || s.state === 'blocked';
/** A label after the first one goes on in lower case, unless it begins with a name. */
const after = (label: string) =>
  /^[A-Z][a-z]/.test(label) ? label[0]!.toLowerCase() + label.slice(1) : label;
/** Up to three are all named; of more, the first two. */
const some = (labels: string[]): string => {
  const named = (labels.length > 3 ? labels.slice(0, 2) : labels)
    .map((l, i) => (i ? after(l) : l))
    .join(', ');
  return labels.length > 3 ? `${named} and ${labels.length - 2} more` : named;
};

export function summary(
  run: RunRow,
  steps: Step[],
): { did: string; bad: string; halted: string; meta: string } {
  const count = Math.max(run.steps, steps.length);
  const ok = steps.filter((s) => !bad(s));
  // A thought is named only where there is nothing else.
  const told = ok.some((s) => s.kind !== 'think') ? ok.filter((s) => s.kind !== 'think') : ok;
  const trouble = steps
    .filter((s) => bad(s) && !stopped(run, s))
    .map((s) => `${s.label} ${s.state}`);
  // Said quietly: you ended these, nothing went wrong.
  const halted = steps.filter((s) => stopped(run, s)).map((s) => `${s.label} stopped`);
  const usd = run.usage?.usd;
  return {
    // Where not all of them are held, the first are unknown: only their number is said.
    did: !count ? '' : steps.length < count ? counted(count) : some(told.map((s) => s.label)),
    bad: some(trouble) || (steps.length < count && run.blocked ? `${run.blocked} blocked` : ''),
    halted: some(halted),
    meta: [
      run.ended ? duration(run.ended - run.began) : '',
      usd == null ? '' : `${run.usage!.estimated ? 'about ' : ''}$${usd.toFixed(2)}`,
    ]
      .filter(Boolean)
      .join(' · '),
  };
}
