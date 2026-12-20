const pad = (n: number) => String(n).padStart(2, '0');

export const formatTime = (d: Date): string => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

export const msUntilNextMinute = (d: Date): number => 60000 - (d.getSeconds() * 1000 + d.getMilliseconds());

/** Calls fn now and at every minute boundary after; returns a stop function. Sleeps between minutes. */
export function everyMinute(fn: (d: Date) => void): () => void {
  let timer: ReturnType<typeof setTimeout>;
  const tick = () => {
    const d = new Date();
    fn(d);
    timer = setTimeout(tick, msUntilNextMinute(d));
  };
  tick();
  return () => clearTimeout(timer);
}
