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
    (window as unknown as { __up: unknown }).__up = { store, view, ix };
    return () => {
      ix.dispose();
      view.dispose();
      activeView = null;
      activeInteraction = null;
    };
  }, []);
  return <div class="canvas-host" ref={host} tabIndex={0} />;
}
