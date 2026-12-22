export type Mat = [number, number, number, number, number, number];

export const IDENT: Mat = [1, 0, 0, 1, 0, 0];

export function mul(p: Mat, q: Mat): Mat {
  return [
    p[0] * q[0] + p[2] * q[1],
    p[1] * q[0] + p[3] * q[1],
    p[0] * q[2] + p[2] * q[3],
    p[1] * q[2] + p[3] * q[3],
    p[0] * q[4] + p[2] * q[5] + p[4],
    p[1] * q[4] + p[3] * q[5] + p[5],
  ];
}

export function invert(m: Mat): Mat {
  const det = m[0] * m[3] - m[1] * m[2] || 1e-12;
  const a = m[3] / det, b = -m[1] / det, c = -m[2] / det, d = m[0] / det;
  return [a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])];
}

export function apply(m: Mat, x: number, y: number): [number, number] {
  return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
}

export function applyVec(m: Mat, x: number, y: number): [number, number] {
  return [m[0] * x + m[2] * y, m[1] * x + m[3] * y];
}

export function scaleOf(m: Mat): number {
  return Math.sqrt(Math.abs(m[0] * m[3] - m[1] * m[2]));
}

export function translate(x: number, y: number): Mat {
  return [1, 0, 0, 1, x, y];
}

export function scaling(s: number): Mat {
  return [s, 0, 0, s, 0, 0];
}

export function isAxisAligned(m: Mat): boolean {
  return Math.abs(m[1]) < 1e-9 && Math.abs(m[2]) < 1e-9;
}

export function rotationOf(m: Mat): number {
  return (Math.atan2(m[1], m[0]) * 180) / Math.PI;
}

export type R = { x: number; y: number; w: number; h: number };

export function boundsOf(m: Mat, x: number, y: number, w: number, h: number): R {
  const p = [apply(m, x, y), apply(m, x + w, y), apply(m, x, y + h), apply(m, x + w, y + h)];
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const [px, py] of p) {
    if (px < x0) x0 = px;
    if (py < y0) y0 = py;
    if (px > x1) x1 = px;
    if (py > y1) y1 = py;
  }
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}

export function intersects(a: R, b: R): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

export function inflate(r: R, d: number): R {
  return { x: r.x - d, y: r.y - d, w: r.w + 2 * d, h: r.h + 2 * d };
}

export function intersect(a: R, b: R): R | null {
  const x0 = Math.max(a.x, b.x), y0 = Math.max(a.y, b.y);
  const x1 = Math.min(a.x + a.w, b.x + b.w), y1 = Math.min(a.y + a.h, b.y + b.h);
  return x1 > x0 && y1 > y0 ? { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } : null;
}

export function union(a: R | null, b: R): R {
  if (!a) return { ...b };
  const x0 = Math.min(a.x, b.x), y0 = Math.min(a.y, b.y);
  return { x: x0, y: y0, w: Math.max(a.x + a.w, b.x + b.w) - x0, h: Math.max(a.y + a.h, b.y + b.h) - y0 };
}

const K = 0.5522848;

export function clampRadii(w: number, h: number, r: [number, number, number, number]): [number, number, number, number] {
  const maxr = Math.min(w, h) / 2;
  return [
    Math.min(Math.max(r[0], 0), maxr),
    Math.min(Math.max(r[1], 0), maxr),
    Math.min(Math.max(r[2], 0), maxr),
    Math.min(Math.max(r[3], 0), maxr),
  ];
}

export function rrect(p: Path2D | CanvasRenderingContext2D, x: number, y: number, w: number, h: number, radii: [number, number, number, number] | null): void {
  if (w <= 0 || h <= 0) return;
  const [tl, tr, br, bl] = radii ? clampRadii(w, h, radii) : [0, 0, 0, 0];
  if (tl + tr + br + bl <= 0) {
    p.rect(x, y, w, h);
    return;
  }
  p.moveTo(x + tl, y);
  p.lineTo(x + w - tr, y);
  if (tr > 0) p.bezierCurveTo(x + w - tr + tr * K, y, x + w, y + tr - tr * K, x + w, y + tr);
  p.lineTo(x + w, y + h - br);
  if (br > 0) p.bezierCurveTo(x + w, y + h - br + br * K, x + w - br + br * K, y + h, x + w - br, y + h);
  p.lineTo(x + bl, y + h);
  if (bl > 0) p.bezierCurveTo(x + bl - bl * K, y + h, x, y + h - bl + bl * K, x, y + h - bl);
  p.lineTo(x, y + tl);
  if (tl > 0) p.bezierCurveTo(x, y + tl - tl * K, x + tl - tl * K, y, x + tl, y);
  p.closePath();
}

export function rrectPath(x: number, y: number, w: number, h: number, radii: [number, number, number, number] | null): Path2D {
  const p = new Path2D();
  rrect(p, x, y, w, h, radii);
  return p;
}
