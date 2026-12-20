const pad = (n: number) => String(n).padStart(2, '0');

export const formatTime = (d: Date): string => `${pad(d.getHours())}:${pad(d.getMinutes())}`;

export const msUntilNextMinute = (d: Date): number => 60000 - (d.getSeconds() * 1000 + d.getMilliseconds());
