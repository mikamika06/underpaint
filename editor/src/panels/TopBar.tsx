import { useEffect, useRef, useState } from 'preact/hooks';
import { store } from '../state/store';
import { Button, Icon, Mark, Menu, Segmented, Select, openPalette, type MenuItem } from '../ui';
import { themePref, setTheme } from '../theme/theme';
import { modes, rightTab, showLeft, showRight } from './model';
import { checksBadge } from './ChecksPanel';
import { openExport } from './ExportDialog';
import { addPage } from './PagesSection';
import { zoomStep, zoom100, zoomFit, zoomSelection, zoomTo, runCode } from './actions';
import { isPhone, isNarrow } from './screen';
import './topbar.css';

export const REPO_URL = 'https://github.com/apps-for-ai-agents/underpaint';

export interface TopBarProps {
  onHome?: () => void;
  onOpenFile?: () => void;
  onNewFile?: () => void;
  onSheet?: (which: 'layers' | 'checks') => void;
}

function FileName() {
  const d = store.active.value;
  const [editing, setEditing] = useState(false);
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (editing) {
      ref.current?.focus();
      ref.current?.select();
    }
  }, [editing]);
  if (!d) return <span class="up-tb-file is-empty">No file</span>;
  const base = d.name.replace(/\.up$/, '');
  const finish = (v: string | null) => {
    setEditing(false);
    const name = v?.trim();
    if (!name || name === base) return;
    store.docs.value = store.docs.value.map((x) => (x.key === d.key ? { ...x, name: d.name.endsWith('.up') ? `${name}.up` : name } : x));
  };
  if (editing)
    return (
      <input
        ref={ref}
        class="up-tb-file-input"
        defaultValue={base}
        spellcheck={false}
        aria-label="File name"
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === 'Enter') finish((e.target as HTMLInputElement).value);
          if (e.key === 'Escape') finish(null);
        }}
        onBlur={(e) => finish((e.target as HTMLInputElement).value)}
      />
    );
  return (
    <button type="button" class="up-tb-file" data-tip="Double-click to rename" onDblClick={() => setEditing(true)}>
      <span class="up-tb-file-name">{base}</span>
      {store.dirty.value && store.live.value.mode === 'served' && <span class="up-tb-dirty" aria-label="Unsaved changes" />}
    </button>
  );
}

function PageSwitch() {
  const pages = store.pages.value;
  const cur = store.page.value;
  if (!pages.length) return null;
  return (
    <Select
      variant="ghost"
      class="up-tb-page"
      value={cur != null ? String(cur) : null}
      menuWidth={200}
      options={pages.map((p) => ({ value: String(p.id), label: p.name, icon: 'file' as const }))}
      onChange={(v) => store.setPage(Number(v))}
    />
  );
}

function LiveState() {
  const l = store.live.value;
  if (l.mode !== 'served') return null;
  const label = l.agentEditing ? 'Agent is editing' : l.connected ? (l.saving ? 'Saving' : 'Live') : 'Offline';
  return (
    <span class={`up-tb-live ${l.agentEditing ? 'is-agent' : l.connected ? 'is-on' : 'is-off'}`} data-tip={l.connected ? 'Changes on disk appear here as they are written' : 'Reconnecting to the file server'}>
      <span class="up-tb-live-dot" />
      {label}
    </span>
  );
}

function ModeSwitch() {
  const ms = modes.value;
  if (ms.length < 2) return null;
  const cur = store.mode.value ?? ms[0];
  if (ms.length === 2 && ms.includes('light') && ms.includes('dark'))
    return (
      <Segmented
        class="up-tb-mode"
        value={cur}
        label="Document mode"
        options={[
          { value: 'light', icon: 'sun', tip: 'Light tokens' },
          { value: 'dark', icon: 'moon', tip: 'Dark tokens' },
        ]}
        onChange={(m) => store.setMode(m)}
      />
    );
  return <Select variant="ghost" icon="palette" value={cur} options={ms.map((m) => ({ value: m, label: m }))} onChange={(m) => store.setMode(m)} tip="Document mode" />;
}

function ZoomMenu() {
  const z = store.viewport.value.zoom;
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);
  const items: MenuItem[] = [
    { label: 'Zoom in', shortcut: 'mod+=', run: () => zoomStep(1) },
    { label: 'Zoom out', shortcut: 'mod+-', run: () => zoomStep(-1) },
    { separator: true },
    { label: 'Zoom to fit', shortcut: 'shift+1', run: zoomFit },
    { label: 'Zoom to selection', shortcut: 'shift+2', disabled: !store.selection.value.length, run: zoomSelection },
    { separator: true },
    { label: 'Zoom to 50%', run: () => zoomTo(0.5) },
    { label: 'Zoom to 100%', shortcut: 'mod+0', run: zoom100 },
    { label: 'Zoom to 200%', run: () => zoomTo(2) },
  ];
  return (
    <>
      <button ref={ref} type="button" class={`up-tb-zoom ${open ? 'is-open' : ''}`} aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} data-tip="Zoom">
        <span class="up-num">{Math.round(z * 100)}%</span>
        <Icon name="chevron-down" size={12} />
      </button>
      <Menu open={open} anchor={ref.current} items={items} onClose={() => setOpen(false)} placement="bottom-end" minWidth={220} />
    </>
  );
}

function ChecksBadge() {
  const c = checksBadge();
  const n = c.errors + c.warnings;
  const go = () => {
    rightTab.value = 'checks';
    showRight.value = true;
  };
  if (!store.active.value) return null;
  return (
    <button type="button" class={`up-tb-checks ${c.errors ? 'is-error' : c.warnings ? 'is-warning' : 'is-ok'}`} onClick={go} data-tip={n ? `${c.errors} errors, ${c.warnings} warnings` : 'All checks pass'}>
      <Icon name={c.errors ? 'octagon-alert' : c.warnings ? 'triangle-alert' : 'circle-check'} size={14} />
      <span class="up-num">{n ? n : 'Checks'}</span>
    </button>
  );
}

export function GitHubStar({ compact }: { compact?: boolean }) {
  return (
    <a class={`up-tb-gh ${compact ? 'is-compact' : ''}`} href={REPO_URL} target="_blank" rel="noopener noreferrer" data-tip="Star Underpaint on GitHub" aria-label="Star Underpaint on GitHub">
      <Icon name="github" size={15} />
      {!compact && <span>Star</span>}
      <Icon name="star" size={13} class="up-tb-gh-star" />
    </a>
  );
}

function mainMenu(p: TopBarProps): MenuItem[] {
  const pref = themePref.value;
  const served = store.live.value.mode === 'served';
  const items: MenuItem[] = [];
  if (p.onHome) items.push({ label: served ? 'All files' : 'Gallery', icon: 'layout-template', run: p.onHome });
  if (p.onNewFile) items.push({ label: 'New file', icon: 'file-plus', run: p.onNewFile });
  if (p.onOpenFile) items.push({ label: 'Open .up file…', icon: 'folder-open', shortcut: 'mod+o', run: p.onOpenFile });
  if (items.length) items.push({ separator: true });
  items.push(
    { label: 'Command palette', icon: 'command', shortcut: 'mod+k', run: () => openPalette() },
    { label: 'Add page', icon: 'file', run: addPage },
    {
      label: 'Edit',
      submenu: [
        { label: 'Undo', shortcut: 'mod+z', disabled: !store.canUndo.value, run: () => store.undo() },
        { label: 'Redo', shortcut: 'shift+mod+z', disabled: !store.canRedo.value, run: () => store.redo() },
      ],
    },
    {
      label: 'View',
      submenu: [
        { label: 'Layers panel', checked: showLeft.value, shortcut: 'mod+\\', run: () => (showLeft.value = !showLeft.value) },
        { label: 'Design panel', checked: showRight.value, run: () => (showRight.value = !showRight.value) },
        { separator: true },
        { label: 'Zoom to fit', shortcut: 'shift+1', run: zoomFit },
        { label: 'Zoom to 100%', shortcut: 'mod+0', run: zoom100 },
      ],
    },
    {
      label: 'Theme',
      submenu: [
        { label: 'System', icon: 'monitor', checked: pref === 'system', run: () => setTheme('system') },
        { label: 'Light', icon: 'sun', checked: pref === 'light', run: () => setTheme('light') },
        { label: 'Dark', icon: 'moon', checked: pref === 'dark', run: () => setTheme('dark') },
      ],
    },
    { separator: true },
    { label: 'Export…', icon: 'download', shortcut: 'shift+mod+e', run: openExport },
    { label: 'Underpaint on GitHub', icon: 'github', run: () => window.open(REPO_URL, '_blank', 'noopener') },
  );
  return items;
}

function MainMenu(p: TopBarProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button ref={ref} type="button" class={`up-tb-mark ${open ? 'is-open' : ''}`} aria-label="Main menu" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        <Mark size={22} />
        <Icon name="chevron-down" size={12} class="up-tb-mark-chev" />
      </button>
      <Menu open={open} anchor={ref.current} items={mainMenu(p)} onClose={() => setOpen(false)} placement="bottom-start" minWidth={232} />
    </>
  );
}

function PhoneMenu(p: TopBarProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLButtonElement>(null);
  const pref = themePref.value;
  const ms = modes.value;
  const c = checksBadge();
  const items: MenuItem[] = [
    { label: 'Layers', icon: 'layers', run: () => p.onSheet?.('layers') },
    { label: 'Checks', icon: c.errors ? 'octagon-alert' : 'circle-check', hint: c.errors + c.warnings ? String(c.errors + c.warnings) : undefined, run: () => p.onSheet?.('checks') },
    { label: 'Zoom to fit', icon: 'maximize', run: zoomFit },
    { separator: true },
    ...(ms.length > 1 ? [{ label: 'Document mode', icon: 'palette' as const, submenu: ms.map((m) => ({ label: m, checked: (store.mode.value ?? ms[0]) === m, run: () => store.setMode(m) })) }] : []),
    {
      label: 'Theme',
      icon: 'sun-medium',
      submenu: [
        { label: 'System', checked: pref === 'system', run: () => setTheme('system') },
        { label: 'Light', checked: pref === 'light', run: () => setTheme('light') },
        { label: 'Dark', checked: pref === 'dark', run: () => setTheme('dark') },
      ],
    },
    ...(p.onHome ? [{ separator: true as const }, { label: 'Gallery', icon: 'layout-template' as const, run: p.onHome }] : []),
  ];
  return (
    <>
      <Button ref={ref} icon="menu" size="lg" aria-label="Menu" onClick={() => setOpen(!open)} active={open} />
      <Menu open={open} anchor={ref.current} items={items} onClose={() => setOpen(false)} placement="bottom-end" minWidth={220} />
    </>
  );
}

export function TopBar(p: TopBarProps) {
  if (isPhone.value) {
    return (
      <header class="up-topbar is-phone" data-panel="topbar">
        <div class="up-tb-left">
          <button type="button" class="up-tb-mark" aria-label="Gallery" onClick={p.onHome}>
            <Mark size={24} />
          </button>
          <div class="up-tb-phone-title">
            <span class="up-tb-file-name">{store.active.value?.name.replace(/\.up$/, '') ?? 'Underpaint'}</span>
            <PageSwitch />
          </div>
        </div>
        <div class="up-tb-right">
          <GitHubStar compact />
          <PhoneMenu {...p} />
        </div>
      </header>
    );
  }
  const served = store.live.value.mode === 'served';
  return (
    <header class="up-topbar" data-panel="topbar">
      <div class="up-tb-left">
        <MainMenu {...p} />
        <span class="up-tb-sep" />
        <FileName />
        <span class="up-tb-slash">/</span>
        <PageSwitch />
        <LiveState />
      </div>
      <div class="up-tb-right">
        <ModeSwitch />
        <ZoomMenu />
        <ChecksBadge />
        {isNarrow.value && <Button icon="panel-right" tip="Design panel" active={showRight.value} onClick={() => (showRight.value = !showRight.value)} />}
        <span class="up-tb-sep" />
        {(served || store.active.value) && (
          <Button icon="play" variant="secondary" tip="Open the exported HTML in a new tab" onClick={() => runCode()} disabled={!store.active.value}>
            Run
          </Button>
        )}
        <Button variant="primary" icon="share" onClick={openExport} disabled={!store.active.value} kbd="shift+mod+e" tip="Export code and images">
          Export
        </Button>
        <GitHubStar />
      </div>
    </header>
  );
}
