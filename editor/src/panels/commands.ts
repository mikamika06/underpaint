import { store, keyOf } from '../state/store';
import type { Op } from '../state/types';
import { registerPaletteSource, matchShortcut, isTypingTarget, toast, type PaletteItem, type IconName } from '../ui';
import { toggleTheme } from '../theme/theme';
import { kindIcon, components, colorTokens, modes, rightTab, leftTab, showLeft, showRight, targets } from './model';
import { labelOf, toggleHidden, toggleLocked, revealSelection, renameRequest } from './LeftPanel';
import { openExport } from './ExportDialog';
import { runAllChecks } from './ChecksPanel';
import { addPage } from './PagesSection';
import { runCode, exportTargetNode } from './actions';
import { removeAutoLayoutOps, applyDirection } from './design/Layout';
import { isContainer, layoutDir } from './design/context';

const ICON_BY_GROUP: Record<string, IconName> = { Edit: 'pencil', Layer: 'layers', View: 'scan', Tools: 'mouse-pointer-2', Insert: 'plus', Panels: 'panel-left', File: 'file' };

let installed = false;

export function insertTarget(): number | null {
  const sel = store.selection.value[0];
  if (sel && !sel.sub) {
    const n = store.rnode(sel);
    if (n && isContainer({ ref: sel, info: null, rn: n }) && !n.instance) return n.id;
    const p = store.parentOf(sel);
    if (p && !p.sub) return p.id;
  }
  return exportTargetNode();
}

export function insertSource(source: string): boolean {
  const parent = insertTarget();
  if (parent == null) {
    toast('Add a screen first', { kind: 'error' });
    return false;
  }
  const res = store.apply([{ op: 'insert', parent, index: -1, source }], { select: 'inserted' });
  if (!res.ok) toast(res.errors[0]?.message ?? 'Could not insert', { kind: 'error' });
  return res.ok;
}

function panelActions(): void {
  const A = (id: string, label: string, shortcut: string | undefined, run: () => void, enabled?: () => boolean) => store.registerAction({ id, label, shortcut, run, group: 'Panels', enabled });
  const hasSel = () => store.selection.value.length > 0;
  const onlyNodes = () => hasSel() && store.selection.value.every((s) => !s.sub);
  A('export', 'Export…', 'shift+mod+e', openExport, () => !!store.active.value);
  A('run-code', 'Run code in a new tab', undefined, () => void runCode(), () => !!store.active.value);
  A('toggle-left', 'Show or hide the layers panel', 'mod+\\', () => (showLeft.value = !showLeft.value));
  A('toggle-right', 'Show or hide the design panel', 'mod+.', () => (showRight.value = !showRight.value));
  A('show-design', 'Design panel', undefined, () => {
    rightTab.value = 'design';
    showRight.value = true;
  });
  A('show-code', 'Code for the selection', 'alt+c', () => {
    rightTab.value = 'code';
    showRight.value = true;
  });
  A('show-checks', 'Checks', 'alt+i', () => {
    rightTab.value = 'checks';
    showRight.value = true;
  });
  A('show-assets', 'Assets', 'alt+2', () => {
    leftTab.value = 'assets';
    showLeft.value = true;
  });
  A('show-layers', 'Layers', 'alt+1', () => {
    leftTab.value = 'layers';
    showLeft.value = true;
  });
  A('toggle-theme', 'Switch the editor between light and dark', undefined, toggleTheme);
  A('rename-layer', 'Rename layer', 'mod+r', () => {
    const s = store.selection.value[store.selection.value.length - 1];
    if (!s || s.sub) return;
    leftTab.value = 'layers';
    showLeft.value = true;
    renameRequest.value = keyOf(s);
  }, () => store.selection.value.length > 0 && !store.selection.value[store.selection.value.length - 1].sub);
  A('add-page', 'Add page', undefined, addPage);
  A('hide-selection', 'Show or hide the selection', 'shift+mod+h', () => toggleHidden(store.selection.value), hasSel);
  A('lock-selection', 'Lock or unlock the selection', 'shift+mod+l', () => toggleLocked(store.selection.value), onlyNodes);
  A('remove-auto-layout', 'Remove auto layout', 'alt+shift+a', () => store.apply(removeAutoLayoutOps(targets.value)), () => targets.value.some((t) => isContainer(t) && layoutDir(t) !== 'none'));
  A('layout-row', 'Horizontal auto layout', undefined, () => applyDirection(targets.value, 'row'), () => targets.value.some(isContainer));
  A('layout-col', 'Vertical auto layout', undefined, () => applyDirection(targets.value, 'col'), () => targets.value.some(isContainer));
  A('run-checks', 'Run checks', undefined, () => {
    const d = runAllChecks();
    toast(d.length ? `${d.length} issues found` : 'All checks pass', { kind: d.length ? 'info' : 'success' });
  });
  A('reveal-layer', 'Reveal the selection in the layers panel', undefined, () => {
    leftTab.value = 'layers';
    showLeft.value = true;
    revealSelection();
  }, hasSel);
  const ms = () => modes.value;
  A('next-mode', 'Next document mode', undefined, () => {
    const list = ms();
    if (list.length < 2) return;
    const i = list.indexOf(store.mode.value ?? list[0]);
    store.setMode(list[(i + 1) % list.length]);
  }, () => ms().length > 1);
}

function onKey(e: KeyboardEvent): void {
  if (e.defaultPrevented || isTypingTarget(e.target)) return;
  for (const a of store.actions.value) {
    if (a.group !== 'Panels' || !a.shortcut) continue;
    if (!matchShortcut(e, a.shortcut)) continue;
    if (a.enabled && !a.enabled()) return;
    e.preventDefault();
    e.stopPropagation();
    a.run();
    return;
  }
}

function actionItems(): PaletteItem[] {
  return store.actions.value.map((a) => ({
      id: `action:${a.id}`,
      label: a.label.replace(/^Tool: (\w)/, (_, c: string) => `${c.toUpperCase()}`),
      group: 'Actions',
      icon: ICON_BY_GROUP[a.group ?? ''] ?? 'command',
      shortcut: a.shortcut,
      keywords: `${a.group ?? ''} ${a.id}`,
      disabled: a.enabled ? !a.enabled() : false,
      run: () => store.runAction(a.id),
    }));
}

function layerItems(q: string): PaletteItem[] {
  if (!q.trim()) return [];
  const out: PaletteItem[] = [];
  for (const n of store.index.value.values()) {
    if (n.sub) continue;
    const label = labelOf(n);
    const parent = store.parentOf(n);
    out.push({
      id: `layer:${keyOf(n)}`,
      label,
      group: 'Layers',
      icon: kindIcon(n),
      tone: n.instance || n.component ? 'component' : undefined,
      hint: parent ? labelOf(parent) : 'Top level',
      keywords: `${n.kind} ${n.name ?? ''}`,
      run: () => {
        store.select([{ id: n.id, sub: null }]);
        store.fitSelection();
        revealSelection();
      },
    });
  }
  return out;
}

function pageItems(): PaletteItem[] {
  return store.pages.value.map((p) => ({
    id: `page:${p.id}`,
    label: p.name,
    group: 'Pages',
    icon: 'file' as IconName,
    hint: p.id === store.page.value ? 'Current' : undefined,
    run: () => store.setPage(p.id),
  }));
}

function componentItems(q: string): PaletteItem[] {
  if (!q.trim()) return [];
  return components.value.map((c) => ({
    id: `component:${c.name}`,
    label: `Insert ${c.name}`,
    group: 'Components',
    icon: 'component' as IconName,
    tone: 'component' as const,
    keywords: c.name,
    run: () => insertSource(c.name),
  }));
}

function tokenItems(q: string): PaletteItem[] {
  if (!q.trim()) return [];
  const sel = targets.value;
  return colorTokens.value.map((t) => ({
    id: `token:${t.name}`,
    label: `$${t.name}`,
    group: 'Tokens',
    icon: 'swatch-book' as IconName,
    hint: sel.length ? `Fill selection · ${t.value}` : t.value,
    keywords: t.name,
    disabled: !sel.length,
    run: () => {
      const ops: Op[] = sel.map((s) => ({ op: 'set', id: s.ref.id, ...(s.ref.sub ? { sub: s.ref.sub } : {}), props: { [s.rn?.kind === 'text' ? 'color' : 'fill']: `$${t.name}` } }) as Op);
      if (ops.length) store.apply(ops);
    },
  }));
}

export function registerEditorCommands(): () => void {
  if (installed) return () => {};
  installed = true;
  panelActions();
  const offs = [
    registerPaletteSource('actions', () => actionItems()),
    registerPaletteSource('pages', () => pageItems()),
    registerPaletteSource('layers', layerItems),
    registerPaletteSource('components', componentItems),
    registerPaletteSource('tokens', tokenItems),
  ];
  window.addEventListener('keydown', onKey);
  return () => {
    offs.forEach((f) => f());
    window.removeEventListener('keydown', onKey);
    installed = false;
  };
}
