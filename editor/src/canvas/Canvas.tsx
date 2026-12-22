import { useEffect, useRef } from 'preact/hooks';
import { store } from '../state/store';
import { CanvasView } from './view';
import { Renderer } from './renderer';
import { GlyphCache } from './glyphs';
import { ImageCache } from './images';
import { resolveImage } from './assets';
import { paintBase } from './overlay';
import { Interaction } from './interact';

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
    activeView = view;
    activeInteraction = ix;
    (window as unknown as { __up: unknown }).__up = { store, view, ix, renderFrame: (id: number, scale: number) => renderFrameUrl(view, id, scale) };
    return () => {
      ix.dispose();
      view.dispose();
      activeView = null;
      activeInteraction = null;
    };
  }, []);
  return <div class="canvas-host" ref={host} tabIndex={0} />;
}
