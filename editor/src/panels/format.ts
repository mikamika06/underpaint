import type { UiPaint, Stop } from '../ui/paint';

export function splitTop(s: string, sep: string): string[] {
  const out: string[] = [];
  let depth = 0;
  let q = false;
  let cur = '';
  for (const c of s) {
    if (c === '"') q = !q;
    if (!q && c === '(') depth++;
    if (!q && c === ')') depth--;
    if (!q && depth === 0 && c === sep) {
      out.push(cur.trim());
      cur = '';
      continue;
    }
    cur += c;
  }
  if (cur.trim()) out.push(cur.trim());
  return out;
}

function parseStops(parts: string[]): Stop[] {
  const raw = parts.map((p) => {
    const m = /^(\S+)(?:\s+(-?[\d.]+)%)?$/.exec(p.trim());
    return { color: m ? m[1] : p.trim(), pos: m && m[2] != null ? parseFloat(m[2]) / 100 : null };
  });
  const n = raw.length;
  return raw.map((r, i) => ({ color: r.color, pos: r.pos ?? (n === 1 ? 0 : i / (n - 1)) }));
}

export function parsePaint(s: string): UiPaint {
  const t = s.trim();
  const fn = /^(linear|radial|image)\((.*)\)$/s.exec(t);
  if (!fn) return { type: 'solid', color: t };
  const args = splitTop(fn[2], ',');
  if (fn[1] === 'linear') {
    const angle = parseFloat(args[0]);
    if (Number.isFinite(angle) && !/[#$]/.test(args[0])) return { type: 'linear', angle, stops: parseStops(args.slice(1)) };
    return { type: 'linear', angle: 180, stops: parseStops(args) };
  }
  if (fn[1] === 'radial') {
    const at = /^at\s+(-?[\d.]+)%\s+(-?[\d.]+)%$/.exec(args[0] ?? '');
    if (at) return { type: 'radial', cx: parseFloat(at[1]) / 100, cy: parseFloat(at[2]) / 100, stops: parseStops(args.slice(1)) };
    return { type: 'radial', cx: 0.5, cy: 0.5, stops: parseStops(args) };
  }
  const fit = (args[1] ?? 'cover') as 'cover' | 'contain' | 'fill';
  return { type: 'image', src: (args[0] ?? '').replace(/^"|"$/g, ''), fit };
}

export function parsePaints(v: string | null): UiPaint[] {
  if (!v || v === 'none') return [];
  return splitTop(v, ';').map(parsePaint);
}

function stopsText(stops: Stop[]): string {
  const sorted = [...stops].sort((a, b) => a.pos - b.pos);
  const even = sorted.every((s, i) => Math.abs(s.pos - (sorted.length === 1 ? 0 : i / (sorted.length - 1))) < 0.005);
  return sorted.map((s) => (even ? s.color : `${s.color} ${Math.round(s.pos * 1000) / 10}%`)).join(',');
}

export function printPaint(p: UiPaint): string {
  if (p.type === 'solid') return p.color;
  if (p.type === 'linear') return `linear(${Math.round(p.angle * 100) / 100},${stopsText(p.stops)})`;
  if (p.type === 'radial') {
    const centred = Math.abs(p.cx - 0.5) < 0.005 && Math.abs(p.cy - 0.5) < 0.005;
    return `radial(${centred ? '' : `at ${Math.round(p.cx * 100)}% ${Math.round(p.cy * 100)}%,`}${stopsText(p.stops)})`;
  }
  return `image(${p.src},${p.fit})`;
}

export function printPaints(list: UiPaint[]): string | null {
  return list.length ? list.map(printPaint).join(';') : null;
}

export interface StrokeV {
  w: number;
  color: string;
  align: 'inside' | 'center' | 'outside';
}

export function parseStroke(v: string | null): StrokeV | null {
  if (!v || v === 'none') return null;
  const parts = splitTop(v, ',');
  let w = 1;
  let color = '#000000';
  let align: StrokeV['align'] = 'inside';
  for (const p of parts) {
    if (/^-?[\d.]+$/.test(p)) w = parseFloat(p);
    else if (p === 'inside' || p === 'center' || p === 'outside') align = p;
    else color = p;
  }
  return { w, color, align };
}

export function printStroke(s: StrokeV): string {
  return `${Math.round(s.w * 100) / 100},${s.color}${s.align === 'inside' ? '' : `,${s.align}`}`;
}

export interface ShadowV {
  x: number;
  y: number;
  blur: number;
  spread: number;
  color: string;
}

export const SHADOW_PRESETS: Record<string, string> = {
  sm: '0,1,2,#0000000F',
  md: '0,4,12,#0000001A',
  lg: '0,12,32,#00000024',
  xl: '0,24,64,#0000002E',
};

export function parseShadows(v: string | null): (ShadowV | { preset: string })[] {
  if (!v || v === 'none') return [];
  return splitTop(v, ';').map((s) => {
    if (SHADOW_PRESETS[s] || s.startsWith('$')) return { preset: s };
    const parts = splitTop(s, ',');
    const nums = parts.filter((p) => /^-?[\d.]+$/.test(p)).map(parseFloat);
    const color = parts.find((p) => !/^-?[\d.]+$/.test(p)) ?? '#0000001A';
    return { x: nums[0] ?? 0, y: nums[1] ?? 0, blur: nums[2] ?? 0, spread: nums[3] ?? 0, color };
  });
}

export function printShadow(s: ShadowV | { preset: string }): string {
  if ('preset' in s) return s.preset;
  const r = (n: number) => Math.round(n * 100) / 100;
  return `${r(s.x)},${r(s.y)},${r(s.blur)}${s.spread ? `,${r(s.spread)}` : ''},${s.color}`;
}

export function printShadows(list: (ShadowV | { preset: string })[]): string | null {
  return list.length ? list.map(printShadow).join(';') : null;
}

export function shadowValue(s: ShadowV | { preset: string }, resolve: (v: string) => string): ShadowV {
  if (!('preset' in s)) return s;
  const raw = SHADOW_PRESETS[s.preset] ?? resolve(s.preset);
  const p = parseShadows(raw)[0];
  return p && !('preset' in p) ? p : { x: 0, y: 4, blur: 12, spread: 0, color: '#0000001A' };
}

export type Pad = [number, number, number, number];

export function parsePad(get: (k: string) => string | null): Pad {
  let t = 0, r = 0, b = 0, l = 0;
  const p = get('pad');
  if (p) {
    const v = splitTop(p, ',').map((x) => parseFloat(x) || 0);
    if (v.length === 1) t = r = b = l = v[0];
    else if (v.length === 2) [t, r, b, l] = [v[0], v[1], v[0], v[1]];
    else if (v.length === 3) [t, r, b, l] = [v[0], v[1], v[2], v[1]];
    else if (v.length >= 4) [t, r, b, l] = [v[0], v[1], v[2], v[3]];
  }
  const px = get('px');
  const py = get('py');
  if (px != null) r = l = parseFloat(px) || 0;
  if (py != null) t = b = parseFloat(py) || 0;
  const one = (k: string) => {
    const v = get(k);
    return v == null ? null : parseFloat(v) || 0;
  };
  t = one('pt') ?? t;
  r = one('pr') ?? r;
  b = one('pb') ?? b;
  l = one('pl') ?? l;
  return [t, r, b, l];
}

export function padProps(p: Pad): Record<string, string | null> {
  const [t, r, b, l] = p.map((x) => Math.round(x * 100) / 100);
  const clear = { px: null, py: null, pt: null, pr: null, pb: null, pl: null };
  if (t === r && r === b && b === l) return { ...clear, pad: t ? String(t) : null };
  if (t === b && r === l) return { ...clear, pad: `${t},${r}` };
  return { ...clear, pad: `${t},${r},${b},${l}` };
}

export function parseRadius(v: string | null): [number, number, number, number] | 'full' | null {
  if (v == null) return null;
  if (v === 'full') return 'full';
  const parts = splitTop(v, ',').map((x) => parseFloat(x) || 0);
  if (parts.length === 1) return [parts[0], parts[0], parts[0], parts[0]];
  if (parts.length === 4) return parts as [number, number, number, number];
  return null;
}
