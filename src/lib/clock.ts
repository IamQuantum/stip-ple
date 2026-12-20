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

const DAYS = ['SUN', 'MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT'];
const MONTHS = ['JAN', 'FEB', 'MAR', 'APR', 'MAY', 'JUN', 'JUL', 'AUG', 'SEP', 'OCT', 'NOV', 'DEC'];
/** The bar's date: `SUN 20 DEC`. */
export const formatDate = (d: Date): string => `${DAYS[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()]}`;
