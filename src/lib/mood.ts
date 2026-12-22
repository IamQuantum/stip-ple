import type { Ink } from './inks';

type Rgb = [number, number, number];
const rgb = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
const hex = (c: Rgb) => '#' + c.map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');
const light = (c: Rgb) =>
  c.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)).reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);

/** WCAG contrast of two `#rrggbb` colours. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [light(rgb(a)), light(rgb(b))].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Hue 0–360, saturation and lightness 0–1. */
function hsl([r, g, b]: Rgb): Rgb {
  const [max, min] = [Math.max(r, g, b), Math.min(r, g, b)];
  const [d, l] = [(max - min) / 255, (max + min) / 510];
  if (!d) return [0, 0, l];
  const h = max === r ? (g - b) / (max - min) : max === g ? 2 + (b - r) / (max - min) : 4 + (r - g) / (max - min);
  return [(h * 60 + 360) % 360, d / (1 - Math.abs(2 * l - 1)), l];
}
function fromHsl(h: number, s: number, l: number): string {
  const part = (n: number) => {
    const k = (n + h / 30) % 12;
    return 255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1)));
  };
  return hex([part(0), part(8), part(4)]);
}

/** The strongest hue of a cover (RGBA pixels), as light or dark as it must be to be seen on the Ink.
 *  null for a cover without colour. */
export function coverAccent(pixels: Uint8ClampedArray, ink: Ink): { accent: string; onAccent: string } | null {
  const hues = Array.from({ length: 12 }, () => ({ count: 0, weight: 0, sum: [0, 0, 0] as Rgb }));
  for (let i = 0; i < pixels.length; i += 4) {
    const c: Rgb = [pixels[i], pixels[i + 1], pixels[i + 2]];
    const strength = (Math.max(...c) - Math.min(...c)) / 255;
    if (strength < 0.2) continue; // grey, or too dark to have a colour
    const hue = hues[Math.round(hsl(c)[0] / 30) % 12];
    hue.count++;
    hue.weight += strength;
    c.forEach((v, n) => (hue.sum[n] += v * strength));
  }
  const best = hues.reduce((a, b) => (b.weight > a.weight ? b : a));
  if (best.count < (pixels.length / 4) * 0.02) return null;
  // an average is duller than the cover looks: keep its hue, start bright, take the nearest lightness that works
  const [h, s] = hsl(best.sum.map((v) => v / best.weight) as Rgb);
  const l = 0.55;
  for (let step = 0; step <= 1; step += 0.01)
    for (const at of [l + step, l - step]) {
      if (at < 0 || at > 1) continue;
      const accent = fromHsl(h, Math.max(s, 0.75), at);
      const onAccent = [ink.onAccent, ink.panel, ink.text, ink.card].find((c) => contrast(c, accent) >= 4.5);
      if (onAccent && contrast(accent, ink.card) >= 3) return { accent, onAccent };
    }
  return null;
}
