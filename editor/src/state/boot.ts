import { store } from './store';
import { fixtureCore } from './fixture';
import type { RenderTree } from './types';

export interface BootResult {
  mode: 'fixture' | 'served' | 'static' | 'none';
  error?: string;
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
  const core = fixtureCore(glyphs);
  store.setCore(core);
  store.open(JSON.stringify(tree), { name: `${name}.up`, key: `fixture:${name}` });
  return { mode: 'fixture' };
}

export async function boot(): Promise<BootResult> {
  const q = new URLSearchParams(location.search);
  const fx = q.get('fixture');
  try {
    if (fx) return await bootFixture(fx);
    return await bootFixture('small');
  } catch (e) {
    return { mode: 'none', error: (e as Error).message };
  }
}
