import { render } from 'preact';
import { useEffect } from 'preact/hooks';
import { signal } from '@preact/signals';
import './main.css';
import './theme/theme';
import { Canvas } from './canvas/Canvas';
import { store } from './state/store';
import { boot, openDemo } from './state/boot';
import { lastLocal } from './state/local';
import { Shell, GalleryPicker, type DemoDoc } from './panels';

const gallery = signal(false);
const BLANK = 'page "Page 1"\n  screen Screen w=393 h=852 x=0 y=0 fill=#FFFFFF\n';

async function thumb(d: DemoDoc): Promise<string | null> {
  const core = store.core.value;
  if (!core || !d.path) return null;
  const text = await (await fetch(d.path)).text();
  const doc = core.open(text);
  try {
    const page = doc.pages()[0];
    if (!page || !doc.png) return null;
    let t = doc.renderTree(page.id, null);
    await core.ready?.();
    t = doc.renderTree(page.id, null);
    const frame = t.nodes.find((n) => n.id === t.frames[0]);
    if (!frame) return null;
    const bytes = doc.png(frame.id, Math.min(1, 520 / Math.max(frame.w, frame.h)));
    if (!bytes || !bytes.length) return null;
    return URL.createObjectURL(new Blob([bytes.slice().buffer], { type: 'image/png' }));
  } finally {
    doc.close?.();
  }
}

function open(text: string, name: string): void {
  if (store.open(text, { name, key: `local:${name}` })) {
    gallery.value = false;
    requestAnimationFrame(() => store.fitAll(false));
  }
}

function App() {
  useEffect(() => {
    boot().then((r) => {
      (window as unknown as { __upBoot: unknown }).__upBoot = r;
      const q = new URLSearchParams(location.search);
      if (r.mode === 'static' && !q.has('doc') && !lastLocal() && store.demos.value.length) gallery.value = true;
      if (r.mode === 'static' && q.has('gallery')) gallery.value = true;
      requestAnimationFrame(() => store.fitAll(false));
    });
  }, []);
  const served = store.live.value.mode === 'served';
  return (
    <>
      <Shell
        canvas={<Canvas />}
        onHome={served ? undefined : () => (gallery.value = true)}
        onNewFile={served ? undefined : () => open(BLANK, 'Untitled.up')}
        onOpenFile={served ? undefined : () => (gallery.value = true)}
      />
      {gallery.value && (
        <GalleryPicker
          docs={store.demos.value.map((d) => ({ name: d.name, title: d.title, path: d.path }))}
          thumb={thumb}
          onOpen={async (d) => {
            if (d.path && (await openDemo(d.path, `${d.name}.up`))) {
              gallery.value = false;
              requestAnimationFrame(() => store.fitAll(false));
            }
          }}
          onNew={() => open(BLANK, 'Untitled.up')}
          onFile={(text, name) => open(text, name)}
          onClose={store.active.value ? () => (gallery.value = false) : undefined}
        />
      )}
    </>
  );
}

render(<App />, document.getElementById('app')!);
