/** Pulses: the Dot stretches for about two seconds to show a change, then shrinks back. */
export type Pulse =
  | { kind: 'volume' | 'brightness'; level: number; muted?: boolean }
  | { kind: 'charging'; level: number }
  | { kind: 'phone'; app: string }
  | { kind: 'told'; words: string }
  | { kind: 'claude'; what: 'asks' | 'done' }
  | { kind: 'song'; title: string; artist: string };

export const PULSE_MS = 2000;

/** The newest Pulse replaces the one showing and restarts the two seconds. */
export function createPulse(onChange: (p: Pulse | null) => void): { show(p: Pulse): void } {
  let timer: ReturnType<typeof setTimeout> | undefined;
  return {
    show(p) {
      clearTimeout(timer);
      onChange(p);
      timer = setTimeout(() => onChange(null), PULSE_MS);
    },
  };
}
