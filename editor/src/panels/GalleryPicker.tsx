import { useEffect, useRef, useState } from 'preact/hooks';
import { Icon, Mark, Button } from '../ui';
import { REPO_URL } from './TopBar';
import './gallery.css';

export interface DemoDoc {
  name: string;
  title: string;
  path?: string;
  text?: string;
  blurb?: string;
  thumb?: string;
}

export interface GalleryPickerProps {
  docs: DemoDoc[];
  onOpen: (d: DemoDoc) => void;
  onNew?: () => void;
  onFile?: (text: string, name: string) => void;
  onClose?: () => void;
  thumb?: (d: DemoDoc) => Promise<string | null>;
}

function Thumb({ doc, make }: { doc: DemoDoc; make?: (d: DemoDoc) => Promise<string | null> }) {
  const [src, setSrc] = useState<string | null>(doc.thumb ?? null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (src || !make) return;
    let alive = true;
    make(doc)
      .then((u) => alive && (u ? setSrc(u) : setFailed(true)))
      .catch(() => alive && setFailed(true));
    return () => {
      alive = false;
    };
  }, [doc.name]);
  return (
    <div class={`up-gal-thumb ${src ? 'has-img' : ''}`}>
      {src ? (
        <img src={src} alt="" draggable={false} />
      ) : (
        <div class={`up-gal-skeleton ${failed ? 'is-failed' : ''}`}>
          <span />
          <span />
          <span />
        </div>
      )}
    </div>
  );
}

export function GalleryPicker(p: GalleryPickerProps) {
  const file = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!p.onClose) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') p.onClose!();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [p.onClose]);
  return (
    <div class="up-gal" role="dialog" aria-label="Open a design">
      <header class="up-gal-top">
        <span class="up-gal-brand">
          <Mark size={24} />
          <span>Underpaint</span>
        </span>
        <span class="up-gal-top-right">
          <a class="up-tb-gh" href={REPO_URL} target="_blank" rel="noopener noreferrer" aria-label="Star Underpaint on GitHub">
            <Icon name="github" size={15} />
            <span>Star on GitHub</span>
            <Icon name="star" size={13} class="up-tb-gh-star" />
          </a>
          {p.onClose && <Button icon="x" size="lg" aria-label="Close" onClick={p.onClose} />}
        </span>
      </header>
      <main class="up-gal-main">
        <h1 class="up-gal-title">Open a design</h1>
        <p class="up-gal-sub">Designs here were written by agents as plain .up text. Open one to inspect, edit and export it, or start a blank file.</p>
        <div class="up-gal-grid">
          {p.docs.map((d) => (
            <button type="button" class="up-gal-card" onClick={() => p.onOpen(d)} data-doc={d.name}>
              <Thumb doc={d} make={p.thumb} />
              <span class="up-gal-card-text">
                <span class="up-gal-card-title">{d.title || d.name}</span>
                <span class="up-gal-card-blurb">{d.blurb ?? `${d.name}.up`}</span>
              </span>
            </button>
          ))}
        </div>
        <div class="up-gal-actions">
          {p.onNew && (
            <button type="button" class="up-gal-action" onClick={p.onNew}>
              <span class="up-gal-action-icon">
                <Icon name="file-plus" size={16} />
              </span>
              <span class="up-gal-action-text">
                <span class="up-gal-card-title">New blank file</span>
                <span class="up-gal-card-blurb">One phone screen to start from</span>
              </span>
            </button>
          )}
          {p.onFile && (
            <button type="button" class="up-gal-action" onClick={() => file.current?.click()}>
              <span class="up-gal-action-icon">
                <Icon name="folder-open" size={16} />
              </span>
              <span class="up-gal-action-text">
                <span class="up-gal-card-title">Open .up file…</span>
                <span class="up-gal-card-blurb">Stays in this browser, nothing is uploaded</span>
              </span>
            </button>
          )}
          <input
            ref={file}
            type="file"
            accept=".up,text/plain"
            hidden
            onChange={async (e) => {
              const f = (e.target as HTMLInputElement).files?.[0];
              if (f && p.onFile) p.onFile(await f.text(), f.name);
              (e.target as HTMLInputElement).value = '';
            }}
          />
        </div>
      </main>
    </div>
  );
}
