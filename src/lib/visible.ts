/** Runs `start` while the page is visible and calls the stop function it returns when hidden.
 *  A hidden Sheet then costs nothing. Returns a cleanup for the whole watch. */
export function whileVisible(start: () => () => void): () => void {
  let stop: (() => void) | undefined;
  const sync = () => {
    stop?.();
    stop = document.visibilityState === 'visible' ? start() : undefined;
  };
  sync();
  document.addEventListener('visibilitychange', sync);
  return () => {
    stop?.();
    document.removeEventListener('visibilitychange', sync);
  };
}
