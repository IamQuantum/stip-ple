export type Dot = 'on' | 'off' | 'hot';

const clamp = (n: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, n));

export function dotRow(total: number, lit: number, hotLast = false): Dot[] {
  const n = clamp(lit, 0, total);
  return Array.from({ length: total }, (_, i) => (i >= n ? 'off' : hotLast && i === n - 1 ? 'hot' : 'on'));
}

export const dotsForPercent = (pct: number, total: number): number => Math.round((clamp(pct, 0, 100) / 100) * total);
