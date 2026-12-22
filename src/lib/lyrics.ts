import type { Lyrics } from './ipc';

/** The line sung at `position`, empty before the first, and when the next one starts. */
export function lineAt(lines: Lyrics, position: number): [string, number | undefined] {
  const next = lines.findIndex(([t]) => t > position);
  const now = next < 0 ? lines.length - 1 : next - 1;
  return [lines[now]?.[1] ?? '', lines[next]?.[0]];
}
