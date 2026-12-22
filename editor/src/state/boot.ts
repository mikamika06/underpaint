import { store } from './store';
import { fixtureCore } from './fixture';
import { adaptCore } from './coreadapter';
import { loadCore } from '../core/wasm';
import { detectServed, openServedFile, startLive } from './live';
import { wireLocal, lastLocal, readLocal } from './local';
import type { RenderTree } from './types';
import { setAssetBase, addAssetSource } from '../canvas/assets';

export interface BootResult {
  mode: 'fixture' | 'served' | 'static' | 'blank' | 'none';
  error?: string;
  ms?: number;
}

async function getJson<T>(url: string): Promise<T> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return (await r.json()) as T;
}

export async function bootFixture(name: string): Promise<BootResult> {
  const [tree, glyphs] = await Promise.all([
    getJson<RenderTree>(`fixtures/${name}/tree.json`),
    getJson<Record<string, Record<string, string>>>(`fixtures/${name}/glyphs.json`),
  ]);
  store.setCore(fixtureCore(glyphs));
  store.open(JSON.stringify(tree), { name: `${name}.up`, key: `fixture:${name}` });
  return { mode: 'fixture' };
}

let rawCore: Awaited<ReturnType<typeof loadCore>> | null = null;

export async function bootCore(): Promise<void> {
  if (rawCore) return;
  rawCore = await loadCore(new URL('underpaint.wasm', document.baseURI));
  store.setCore(adaptCore(rawCore as unknown as Parameters<typeof adaptCore>[0]));
  rawCore.fonts.onLoad(() => store.refresh());
  rawCore.packs.onLoad(() => store.refresh());
  const core = rawCore;
  addAssetSource((src) => core.asset(src));
}

export function openText(text: string, name = 'Untitled.up', key?: string): number[] {
  const e = store.open(text, { name, key: key ?? `doc:${name}` });
  return e ? store.tree.value?.frames ?? [] : [];
}

export async function openDemo(path: string, name?: string): Promise<boolean> {
  const r = await fetch(path);
  if (!r.ok) return false;
  const text = await r.text();
  const nm = name ?? path.split('/').pop() ?? 'demo.up';
  const saved = readLocal(nm);
  setAssetBase(path);
  return !!store.open(saved ?? text, { name: nm, key: `local:${nm}` });
}

export async function boot(): Promise<BootResult> {
  const t0 = performance.now();
  const q = new URLSearchParams(location.search);
  const fx = q.get('fixture');
  try {
    if (fx) return await bootFixture(fx);
    await bootCore();
    if (q.has('blank')) return { mode: 'blank', ms: performance.now() - t0 };
    const files = await detectServed();
    if (files) {
      const want = q.get('file') ?? files.find((f) => f.endsWith('.up')) ?? files[0];
      if (want) await openServedFile(want);
      startLive(files);
      return { mode: 'served', ms: performance.now() - t0 };
    }
    store.live.value = { ...store.live.peek(), mode: 'static' };
    wireLocal();
    try {
      store.demos.value = await getJson('demo/index.json');
    } catch {
      store.demos.value = [];
    }
    const docParam = q.get('doc');
    const demo = store.demos.value.find((d) => d.name === docParam) ?? null;
    const last = lastLocal();
    if (demo) await openDemo(demo.path, `${demo.name}.up`);
    else if (last && readLocal(last)) {
      setAssetBase('demo/');
      store.open(readLocal(last)!, { name: last, key: `local:${last}` });
    }
    else if (store.demos.value[0]) await openDemo(store.demos.value[0].path, `${store.demos.value[0].name}.up`);
    return { mode: 'static', ms: performance.now() - t0 };
  } catch (e) {
    console.error(e);
    return { mode: 'none', error: (e as Error).message };
  }
}

export function registerAssets(map: Record<string, string>): void {
  addAssetSource(async (src) => {
    const b = map[src];
    if (!b) return null;
    const bin = atob(b);
    const out = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
    return out;
  });
}

export function corePngUrl(id: number, scale: number): string | null {
  const bytes = store.png(id, scale);
  if (!bytes) return null;
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return `data:image/png;base64,${btoa(s)}`;
}
