import { store } from '../state/store';
import { loadImageUrl, loadImageBytes } from './images';

export type AssetSource = (src: string) => Promise<Uint8Array | null>;

let extra: AssetSource | null = null;

export function setAssetSource(fn: AssetSource | null): void {
  extra = fn;
}

export async function resolveImage(src: string): Promise<CanvasImageSource | null> {
  if (src.startsWith('data:') || src.startsWith('blob:') || src.startsWith('http:') || src.startsWith('https:')) return loadImageUrl(src);
  if (extra) {
    const b = await extra(src);
    if (b) return loadImageBytes(b);
  }
  if (store.live.value.mode === 'served') return loadImageUrl(`/api/asset?src=${encodeURIComponent(src)}`);
  return null;
}
