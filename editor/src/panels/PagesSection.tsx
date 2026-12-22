import { signal } from '@preact/signals';
import { useEffect, useRef, useState } from 'preact/hooks';
import { store } from '../state/store';
import { Button, Icon, openContextMenu, toast } from '../ui';

const collapsed = signal(false);

function nextName(): string {
  const names = new Set(store.pages.value.map((p) => p.name));
  for (let i = store.pages.value.length + 1; ; i++) if (!names.has(`Page ${i}`)) return `Page ${i}`;
}

export function addPage(): void {
  const res = store.apply([{ op: 'page.add', name: nextName() }]);
  if (!res.ok) {
    toast(res.errors[0]?.message ?? 'Could not add a page', { kind: 'error' });
    return;
  }
  const pages = store.pages.value;
  const id = res.inserted?.[0] ?? pages[pages.length - 1]?.id;
  if (id != null) store.setPage(id);
}

export function PagesSection() {
  const pages = store.pages.value;
  const cur = store.page.value;
  const [renaming, setRenaming] = useState<number | null>(null);
  return (
    <section class={`up-pages ${collapsed.value ? 'is-collapsed' : ''}`}>
      <header class="up-pages-head">
        <button type="button" class="up-pages-title" onClick={() => (collapsed.value = !collapsed.value)} aria-expanded={!collapsed.value}>
          <span>Pages</span>
          <Icon name={collapsed.value ? 'chevron-right' : 'chevron-down'} size={12} class="up-pages-chev" />
        </button>
        {collapsed.value && <span class="up-pages-current">{pages.find((p) => p.id === cur)?.name}</span>}
        <Button icon="plus" tip="Add page" onClick={addPage} />
      </header>
      {!collapsed.value && (
        <div class="up-pages-list" role="listbox" aria-label="Pages">
          {pages.map((p) => (
            <div
              key={p.id}
              role="option"
              aria-selected={p.id === cur}
              class={`up-page ${p.id === cur ? 'is-on' : ''}`}
              onClick={() => store.setPage(p.id)}
              onDblClick={() => setRenaming(p.id)}
              onContextMenu={(e) =>
                openContextMenu(e, [
                  { label: 'Rename', run: () => setRenaming(p.id) },
                  { label: 'Add page', run: addPage },
                  { separator: true },
                  {
                    label: 'Delete page',
                    danger: true,
                    disabled: pages.length < 2,
                    run: () => {
                      const res = store.apply([{ op: 'page.delete', id: p.id }]);
                      if (!res.ok) toast(res.errors[0]?.message ?? 'Could not delete the page', { kind: 'error' });
                    },
                  },
                ])
              }
            >
              <span class="up-page-check">{p.id === cur && <Icon name="check" size={14} />}</span>
              {renaming === p.id ? (
                <PageRename
                  value={p.name}
                  onDone={(v) => {
                    setRenaming(null);
                    if (v && v !== p.name) store.apply([{ op: 'page.rename', id: p.id, name: v }]);
                  }}
                />
              ) : (
                <span class="up-page-name">{p.name}</span>
              )}
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function PageRename({ value, onDone }: { value: string; onDone: (v: string | null) => void }) {
  const ref = useRef<HTMLInputElement>(null);
  const done = useRef(false);
  useEffect(() => {
    ref.current?.focus();
    ref.current?.select();
  }, []);
  const finish = (v: string | null) => {
    if (done.current) return;
    done.current = true;
    onDone(v?.trim() || null);
  };
  return (
    <input
      ref={ref}
      class="up-tree-rename"
      defaultValue={value}
      spellcheck={false}
      onClick={(e) => e.stopPropagation()}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === 'Enter') finish((e.target as HTMLInputElement).value);
        else if (e.key === 'Escape') finish(null);
      }}
      onBlur={(e) => finish((e.target as HTMLInputElement).value)}
    />
  );
}
