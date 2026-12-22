import type { Paint, RNode, RenderTree } from '../../editor/src/state/types';
import type { Core } from '../../editor/src/core/wasm';

function rrect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number[]): void {
  ctx.beginPath();
  if (r.every((v) => v <= 0)) {
    ctx.rect(x, y, w, h);
    return;
  }
  ctx.roundRect(x, y, w, h, r);
}

function style(ctx: CanvasRenderingContext2D, p: Paint, x: number, y: number, w: number, h: number): string | CanvasGradient {
  if (p.t === 'solid') return p.c;
  if (p.t === 'linear') {
    const a = (p.angle * Math.PI) / 180;
    const dx = Math.sin(a);
    const dy = -Math.cos(a);
    const half = (w * Math.abs(dx) + h * Math.abs(dy)) / 2;
    const cx = x + w / 2;
    const cy = y + h / 2;
    const g = ctx.createLinearGradient(cx - dx * half, cy - dy * half, cx + dx * half, cy + dy * half);
    for (const [pos, c] of p.stops) g.addColorStop(pos, c);
    return g;
  }
  return '#00000000';
}

export function drawTree(ctx: CanvasRenderingContext2D, core: Core, tree: RenderTree, images: Map<string, ImageBitmap>, scale: number): void {
  const nodes = tree.nodes;
  const glyphs = new Map<string, Path2D>();
  const glyph = (font: string, gid: number): Path2D => {
    const k = `${font}#${gid}`;
    let p = glyphs.get(k);
    if (!p) {
      p = new Path2D(core.glyphPath(font, gid));
      glyphs.set(k, p);
    }
    return p;
  };
  const draw = (i: number): number => {
    const n: RNode & { end: number } = nodes[i] as RNode & { end: number };
    if (!n.visible) return n.end;
    ctx.save();
    if (n.opacity < 1) ctx.globalAlpha *= n.opacity;
    const x = n.m[4];
    const y = n.m[5];
    for (const e of n.effects) {
      if (e.t !== 'drop') continue;
      ctx.save();
      ctx.shadowColor = e.c;
      ctx.shadowBlur = e.blur * scale;
      ctx.shadowOffsetX = (e.x + 100000) * scale;
      ctx.shadowOffsetY = e.y * scale;
      ctx.fillStyle = '#000';
      rrect(ctx, x - 100000 - e.spread, y - e.spread, n.w + 2 * e.spread, n.h + 2 * e.spread, n.radius.map((r) => (r > 0 ? r + e.spread : r)));
      ctx.fill();
      ctx.restore();
    }
    for (const f of [...n.fills].reverse()) {
      ctx.fillStyle = style(ctx, f, x, y, n.w, n.h);
      rrect(ctx, x, y, n.w, n.h, n.radius);
      ctx.fill();
    }
    if (n.image) {
      const bm = images.get(n.image.src);
      ctx.save();
      rrect(ctx, x, y, n.w, n.h, n.radius);
      ctx.clip();
      if (bm) {
        const iw = bm.width;
        const ih = bm.height;
        let sx = n.w / iw;
        let sy = n.h / ih;
        if (n.image.fit === 'cover') sx = sy = Math.max(sx, sy);
        if (n.image.fit === 'contain') sx = sy = Math.min(sx, sy);
        ctx.drawImage(bm, x + (n.w - iw * sx) / 2, y + (n.h - ih * sy) / 2, iw * sx, ih * sy);
      } else {
        ctx.fillStyle = '#E5E7EB';
        ctx.fillRect(x, y, n.w, n.h);
      }
      ctx.restore();
    }
    if (n.text) {
      for (const run of n.text.runs) {
        ctx.fillStyle = run.c;
        for (const [gid, gx, gy] of run.glyphs) {
          ctx.save();
          ctx.translate(x + gx, y + gy);
          ctx.scale(run.size, run.size);
          ctx.fill(glyph(run.font, gid));
          ctx.restore();
        }
      }
      for (const d of n.text.deco) {
        ctx.fillStyle = d.c;
        ctx.fillRect(x + d.x, y + d.y, d.w, d.h);
      }
    }
    if (n.shape) {
      ctx.save();
      ctx.translate(x, y);
      for (const p of n.shape.paths) {
        const path = new Path2D(p.d);
        if (p.fill) {
          ctx.fillStyle = style(ctx, p.fill, 0, 0, n.w, n.h);
          ctx.fill(path);
        }
        if (p.stroke) {
          ctx.strokeStyle = style(ctx, p.stroke, 0, 0, n.w, n.h);
          ctx.lineWidth = p.sw;
          ctx.lineCap = p.cap ?? 'butt';
          ctx.lineJoin = p.join ?? 'miter';
          ctx.stroke(path);
        }
      }
      ctx.restore();
    }
    let j = i + 1;
    if (j < n.end) {
      ctx.save();
      if (n.clip) {
        rrect(ctx, x, y, n.w, n.h, n.radius);
        ctx.clip();
      }
      while (j < n.end) j = draw(j);
      ctx.restore();
    }
    for (const s of n.strokes) {
      ctx.strokeStyle = style(ctx, s.paint, x, y, n.w, n.h);
      ctx.lineWidth = s.w;
      rrect(ctx, x + s.w / 2, y + s.w / 2, Math.max(0, n.w - s.w), Math.max(0, n.h - s.w), n.radius.map((r) => Math.max(0, r - s.w / 2)));
      ctx.stroke();
    }
    ctx.restore();
    return n.end;
  };
  let i = 0;
  while (i < nodes.length) i = draw(i);
}
