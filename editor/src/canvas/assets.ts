import { store } from '../state/store';
import { loadImageUrl, loadImageBytes } from './images';

export type AssetSource = (src: string) => Promise<Uint8Array | null>;

let extra: AssetSource | null = null;
let base: string | null = null;
let refreshTimer: ReturnType<typeof setTimeout> | null = null;
const fed = new Set<string>();

export function setAssetSource(fn: AssetSource | null): void {
  extra = fn;
}

export function setAssetBase(url: string | null): void {
  base = url;
}

async function fetchBytes(url: string): Promise<Uint8Array | null> {
  try {
    const r = await fetch(url, { cache: 'force-cache' });
    if (!r.ok) return null;
    const type = r.headers.get('content-type') ?? '';
    if (type.includes('text/html')) return null;
    return new Uint8Array(await r.arrayBuffer());
  } catch {
    return null;
  }
}

function feedCore(src: string, bytes: Uint8Array): void {
  const core = store.core.peek();
  if (!core?.addImage || fed.has(src)) return;
  try {
    core.addImage(src, bytes);
    fed.add(src);
  } catch {
    return;
  }
  if (refreshTimer) return;
  refreshTimer = setTimeout(() => {
    refreshTimer = null;
    if (store.active.peek()) store.refresh();
  }, 30);
}

export async function resolveImage(src: string): Promise<CanvasImageSource | null> {
  if (src.startsWith('data:') || src.startsWith('blob:') || src.startsWith('http:') || src.startsWith('https:')) return loadImageUrl(src);
  let bytes = extra ? await extra(src) : null;
  if (!bytes && store.live.peek().mode === 'served') bytes = await fetchBytes(`/api/asset?src=${encodeURIComponent(src)}`);
  if (!bytes && base) bytes = await fetchBytes(new URL(src, new URL(base, document.baseURI)).toString());
  if (!bytes) return null;
  feedCore(src, bytes);
  return loadImageBytes(bytes);
}
