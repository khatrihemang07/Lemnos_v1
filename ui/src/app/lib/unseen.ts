// A page that cannot be seen (the app left behind, a window minimised, closed or covered, a
// hidden tab) reads nothing and runs no clock: with chats at work it would read several times
// a second for nobody.
export const unseen = (): boolean => document.visibilityState === 'hidden';

/** Calls `told` each time the page goes from sight or comes back. Returns the way to stop. */
export function onSeen(told: (unseen: boolean) => void): () => void {
  const heard = () => told(unseen());
  document.addEventListener('visibilitychange', heard);
  return () => document.removeEventListener('visibilitychange', heard);
}
