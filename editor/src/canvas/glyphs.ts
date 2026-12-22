import type { GlyphRun } from '../state/types';

export type GlyphSource = (font: string, gid: number) => string;

export class GlyphCache {
  private paths = new Map<string, Path2D | null>();
  private runs = new WeakMap<GlyphRun, Path2D>();
  constructor(public source: GlyphSource) {}

  glyph(font: string, gid: number): Path2D | null {
    const k = `${font}|${gid}`;
    let p = this.paths.get(k);
    if (p === undefined) {
      let d = '';
      try {
        d = this.source(font, gid);
      } catch {
        d = '';
      }
      p = d ? new Path2D(d) : null;
      this.paths.set(k, p);
    }
    return p;
  }

  run(r: GlyphRun): Path2D {
    let p = this.runs.get(r);
    if (p) return p;
    p = new Path2D();
    const s = r.size;
    for (const [gid, x, y] of r.glyphs) {
      const g = this.glyph(r.font, gid);
      if (g) p.addPath(g, { a: s, b: 0, c: 0, d: s, e: x, f: y });
    }
    this.runs.set(r, p);
    return p;
  }

  clear(): void {
    this.paths.clear();
    this.runs = new WeakMap();
  }
}
