export type ImageResolver = (src: string) => Promise<CanvasImageSource | null>;

type Entry = { img: CanvasImageSource | null; w: number; h: number; state: 'loading' | 'ok' | 'error' };

export class ImageCache {
  private map = new Map<string, Entry>();
  private listeners = new Set<(src: string) => void>();
  constructor(public resolver: ImageResolver) {}

  onLoad(fn: (src: string) => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  get(src: string): Entry {
    let e = this.map.get(src);
    if (e) return e;
    e = { img: null, w: 0, h: 0, state: 'loading' };
    this.map.set(src, e);
    const entry = e;
    this.resolver(src)
      .then((img) => {
        if (!img) {
          entry.state = 'error';
          return;
        }
        entry.img = img;
        const any = img as { width?: number; height?: number; naturalWidth?: number; naturalHeight?: number };
        entry.w = any.naturalWidth || any.width || 0;
        entry.h = any.naturalHeight || any.height || 0;
        entry.state = 'ok';
      })
      .catch(() => {
        entry.state = 'error';
      })
      .finally(() => {
        for (const fn of this.listeners) fn(src);
      });
    return e;
  }

  forget(src: string): void {
    this.map.delete(src);
  }
}

export async function loadImageUrl(url: string): Promise<CanvasImageSource | null> {
  const res = await fetch(url);
  if (!res.ok) return null;
  const blob = await res.blob();
  return createImageBitmap(blob);
}

export async function loadImageBytes(bytes: Uint8Array, type = ''): Promise<CanvasImageSource | null> {
  const blob = new Blob([bytes as BlobPart], type ? { type } : {});
  return createImageBitmap(blob);
}
