export interface RGBA {
  r: number;
  g: number;
  b: number;
  a: number;
}

export interface HSVA {
  h: number;
  s: number;
  v: number;
  a: number;
}

const NAMED: Record<string, string> = {
  white: '#FFFFFF',
  black: '#000000',
  transparent: '#00000000',
  red: '#FF0000',
  green: '#008000',
  blue: '#0000FF',
};

export function parseColor(input: string | null | undefined): RGBA | null {
  if (!input) return null;
  let s = input.trim();
  const named = NAMED[s.toLowerCase()];
  if (named) s = named;
  const m = /^#?([0-9a-f]{3,8})$/i.exec(s);
  if (m) {
    let h = m[1];
    if (h.length === 3 || h.length === 4) h = h.split('').map((c) => c + c).join('');
    if (h.length !== 6 && h.length !== 8) return null;
    return {
      r: parseInt(h.slice(0, 2), 16),
      g: parseInt(h.slice(2, 4), 16),
      b: parseInt(h.slice(4, 6), 16),
      a: h.length === 8 ? parseInt(h.slice(6, 8), 16) / 255 : 1,
    };
  }
  const f = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)(?:[\s,/]+([\d.]+%?))?\s*\)$/i.exec(s);
  if (f) {
    const a = f[4] == null ? 1 : f[4].endsWith('%') ? parseFloat(f[4]) / 100 : parseFloat(f[4]);
    return { r: +f[1], g: +f[2], b: +f[3], a };
  }
  return null;
}

const hx = (n: number) => Math.round(Math.max(0, Math.min(255, n))).toString(16).padStart(2, '0').toUpperCase();

export function toHex(c: RGBA, alpha: 'auto' | 'always' | 'never' = 'auto'): string {
  const base = `#${hx(c.r)}${hx(c.g)}${hx(c.b)}`;
  const a = Math.round(c.a * 255);
  if (alpha === 'never' || (alpha === 'auto' && a >= 255)) return base;
  return base + hx(a);
}

export function rgbToHsv({ r, g, b, a }: RGBA): HSVA {
  const R = r / 255, G = g / 255, B = b / 255;
  const max = Math.max(R, G, B), min = Math.min(R, G, B);
  const d = max - min;
  let h = 0;
  if (d) {
    if (max === R) h = ((G - B) / d) % 6;
    else if (max === G) h = (B - R) / d + 2;
    else h = (R - G) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return { h, s: max ? d / max : 0, v: max, a };
}

export function hsvToRgb({ h, s, v, a }: HSVA): RGBA {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let r = 0, g = 0, b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return { r: (r + m) * 255, g: (g + m) * 255, b: (b + m) * 255, a };
}

export function hsvToHex(c: HSVA): string {
  return toHex(hsvToRgb(c));
}

export function normalizeHex(input: string): string | null {
  const c = parseColor(input.startsWith('#') ? input : `#${input}`);
  return c ? toHex(c) : null;
}

export function luminance({ r, g, b }: RGBA): number {
  const f = (v: number) => {
    v /= 255;
    return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
}

export function cssColor(input: string | null | undefined): string {
  const c = parseColor(input ?? '');
  if (!c) return 'transparent';
  return `rgba(${Math.round(c.r)}, ${Math.round(c.g)}, ${Math.round(c.b)}, ${+c.a.toFixed(3)})`;
}

export function withAlpha(hex: string, a: number): string {
  const c = parseColor(hex);
  if (!c) return hex;
  return toHex({ ...c, a });
}

export function opaque(hex: string): string {
  const c = parseColor(hex);
  return c ? toHex({ ...c, a: 1 }) : hex;
}
