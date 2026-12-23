export interface Stop {
  pos: number;
  color: string;
}

export type UiPaint =
  | { type: 'solid'; color: string }
  | { type: 'linear'; angle: number; stops: Stop[] }
  | { type: 'radial'; cx: number; cy: number; stops: Stop[] }
  | { type: 'image'; src: string; fit: 'cover' | 'contain' | 'fill' };

export interface TokenColor {
  name: string;
  value: string;
  group?: string;
  kit?: boolean;
}

export type Resolve = (color: string) => string;

export function stopsCss(stops: Stop[], resolve: Resolve): string {
  return [...stops]
    .sort((a, b) => a.pos - b.pos)
    .map((s) => `${resolve(s.color)} ${Math.round(s.pos * 1000) / 10}%`)
    .join(', ');
}

export function paintCss(p: UiPaint, resolve: Resolve): string {
  if (p.type === 'solid') return resolve(p.color);
  if (p.type === 'linear') return `linear-gradient(${p.angle}deg, ${stopsCss(p.stops, resolve)})`;
  if (p.type === 'radial') return `radial-gradient(circle at ${p.cx * 100}% ${p.cy * 100}%, ${stopsCss(p.stops, resolve)})`;
  return 'var(--fill-2)';
}

export function interpolateAt(stops: Stop[], pos: number, resolve: Resolve, parse: (s: string) => { r: number; g: number; b: number; a: number } | null): { r: number; g: number; b: number; a: number } {
  const st = [...stops].sort((a, b) => a.pos - b.pos);
  const col = (s: Stop) => parse(resolve(s.color)) ?? { r: 0, g: 0, b: 0, a: 1 };
  if (pos <= st[0].pos) return col(st[0]);
  for (let i = 1; i < st.length; i++) {
    if (pos <= st[i].pos) {
      const a = col(st[i - 1]);
      const b = col(st[i]);
      const t = (pos - st[i - 1].pos) / Math.max(1e-6, st[i].pos - st[i - 1].pos);
      return { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t };
    }
  }
  return col(st[st.length - 1]);
}
