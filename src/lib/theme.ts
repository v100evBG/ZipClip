type Rgb = [number, number, number];

const parse = (hex: string): Rgb => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as Rgb;
const css = (c: Rgb) => `rgb(${c.map(Math.round).join(" ")})`;
const mix = (a: Rgb, b: Rgb, amount: number) => a.map((v, i) => v + (b[i] - v) * amount) as Rgb;

function luminance(c: Rgb): number {
  const [r, g, b] = c.map((v) => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
export function contrast(a: Rgb, b: Rgb): number {
  const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
}

const INK: Rgb = [22, 25, 29], WHITE: Rgb = [255, 255, 255], DARK_BG: Rgb = [23, 25, 28];

/** Black or white, whichever is easier to read on this colour. */
export const textOn = (hex: string) => css(contrast(parse(hex), WHITE) >= contrast(parse(hex), INK) ? WHITE : INK);

/** Any accent colour must stay readable, so text and outline shades are derived from it. */
export function applyTheme(accentHex: string, dark: boolean) {
  const accent = parse(accentHex), bg = dark ? DARK_BG : WHITE, away = dark ? WHITE : INK;
  let line = accent;
  for (let i = 1; contrast(line, bg) < 3.2 && i <= 20; i++) line = mix(accent, away, i / 20);
  const root = document.documentElement;
  root.dataset.theme = dark ? "dark" : "light";
  root.style.setProperty("--accent", css(accent));
  root.style.setProperty("--on-accent", css(contrast(accent, WHITE) >= contrast(accent, INK) ? WHITE : INK));
  root.style.setProperty("--accent-line", css(line));
  root.style.setProperty("--accent-soft", css(mix(bg, accent, dark ? 0.26 : 0.15)));
}
