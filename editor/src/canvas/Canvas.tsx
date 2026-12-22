import { useEffect, useRef } from 'preact/hooks';
import { unionRect, store } from '../state/store';
import { CanvasView } from './view';
import { Renderer } from './renderer';
import { GlyphCache } from './glyphs';
import { ImageCache } from './images';
import { resolveImage } from './assets';
import { paintBase } from './overlay';
import { Interaction } from './interact';
import { LiveBadge } from './LiveBadge';
import { corePngUrl, openText, registerAssets } from '../state/boot';
import { indexTree } from './renderer';
import { keyOf } from '../state/tree';
import type { RNode } from '../state/types';
import { boundsOf, intersects } from './geom';

export let activeView: CanvasView | null = null;
export let activeInteraction: Interaction | null = null;

export function renderFrameUrl(view: CanvasView, id: number, scale: number): string | null {
  const tree = store.tree.value;
  const n = store.rnode({ id });
  if (!tree || !n) return null;
  const w = Math.ceil(n.w * scale), h = Math.ceil(n.h * scale);
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  const ctx = c.getContext('2d')!;
  view.renderer.drawRoots(ctx, tree, [n], [scale, 0, 0, scale, -n.m[4] * scale, -n.m[5] * scale]);
  return c.toDataURL('image/png');
}

export function makeRenderer(): Renderer {
  const glyphs = new GlyphCache((font, gid) => store.core.value?.glyphPath(font, gid) ?? '');
  const images = new ImageCache(resolveImage);
  return new Renderer(glyphs, images);
}

export function Canvas() {
  const host = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = host.current!;
    const view = new CanvasView(el, makeRenderer());
    view.painters.push(paintBase);
    const ix = new Interaction(view);
    const offReplace = store.on('replaced', (r) => {
      if (r.by === 'editor' || !r.added.length) return;
      const tree = store.tree.value;
      if (!tree) return;
      const added = new Set(r.added);
      const keys = tree.nodes.filter((n) => added.has(n.id) && !n.sub).map((n) => keyOf(n));
      view.animateIn(keys, 300);
      if (store.interacting.value) return;
      const roots = indexTree(tree).roots.filter((n) => added.has(n.id));
      if (!roots.length) return;
      const pv = view.pageViewRect();
      const rect = (n: RNode) => boundsOf(n.m as [number, number, number, number, number, number], 0, 0, n.w, n.h);
      const inside = (b: { x: number; y: number; w: number; h: number }) => b.x >= pv.x && b.y >= pv.y && b.x + b.w <= pv.x + pv.w && b.y + b.h <= pv.y + pv.h;
      const fresh = roots.map(rect);
      if (fresh.every(inside)) return;
      const zoom = store.viewport.value.zoom;
      const seen = fresh.some((b) => intersects(b, pv));
      if (zoom > 1 && seen) return;
      const ctx = zoom <= 1 ? indexTree(tree).roots.filter((n) => !added.has(n.id)).map(rect).filter((b) => intersects(b, pv)) : [];
      const u = unionRect([...ctx, ...fresh])!;
      store.zoomTo(u, { padding: 80, maxZoom: Math.min(1, zoom) });
    });
    activeView = view;
    activeInteraction = ix;
    const w = window as unknown as Record<string, unknown>;
    w.__up = { store, view, ix, renderFrame: (id: number, scale: number) => renderFrameUrl(view, id, scale), corePng: (id: number, scale: number) => corePngUrl(id, scale) };
    w.__upOpenText = (text: string) => openText(text, 'test.up', 'test');
    w.__upAssets = (map: Record<string, string>) => registerAssets(map);
    return () => {
      offReplace();
      ix.dispose();
      view.dispose();
      activeView = null;
      activeInteraction = null;
    };
  }, []);
  return (
    <>
      <div class="canvas-host" ref={host} tabIndex={0} />
      <LiveBadge />
    </>
  );
}
