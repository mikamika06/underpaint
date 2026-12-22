import { computed, effect } from '@preact/signals';
import { store } from '../state/store';
import type { Defect, Op } from '../state/types';
import { Button, Icon, toast } from '../ui';
import './checks.css';

type D = Omit<Defect, 'fix'> & { node?: { id: number; sub?: string | null } | null; fix?: string | { props?: Record<string, string | null> } | null };

const FIX_KEYS = new Set([
  'w', 'h', 'minw', 'minh', 'maxw', 'maxh', 'color', 'fill', 'size', 'gap', 'pad', 'px', 'py', 'pt', 'pr', 'pb', 'pl', 'lh', 'weight',
  'maxlines', 'radius', 'stroke', 'opacity', 'tracking', 'align', 'justify', 'wrap', 'clip', 'alt', 'label', 'role', 'font', 'visible',
]);

export function fixProps(d: D): Record<string, string> | null {
  const f = d.fix;
  if (!f) return null;
  if (typeof f === 'object') {
    const p = f.props ?? null;
    if (!p) return null;
    const out: Record<string, string> = {};
    for (const [k, v] of Object.entries(p)) if (v != null) out[k] = String(v);
    return Object.keys(out).length ? out : null;
  }
  const out: Record<string, string> = {};
  for (const m of f.matchAll(/(?:^|[\s(,;])([a-z][a-z.]*)=("(?:[^"\\]|\\.)*"|[^\s,;)]+)/g)) {
    const key = m[1];
    if (!FIX_KEYS.has(key.split('.').pop()!)) continue;
    if (key in out) continue;
    out[key] = m[2];
  }
  if (/\(or [^)]*\)/.test(f)) {
    const alt = f.match(/\(or ([^)]*)\)/)![1];
    for (const k of Object.keys(out)) if (alt.includes(`${k}=`)) delete out[k];
  }
  return Object.keys(out).length ? out : null;
}

function fixText(d: D): string | null {
  if (!d.fix) return null;
  return typeof d.fix === 'string' ? d.fix : null;
}

function targetOf(d: D): { id: number; sub: string | null } | null {
  if (d.node && typeof d.node.id === 'number') return { id: d.node.id, sub: d.node.sub ?? null };
  const n = store.tree.value?.nodes.find((x) => x.path === d.path);
  return n ? { id: n.id, sub: n.sub } : null;
}

export const checkCounts = computed(() => {
  let errors = 0;
  let warnings = 0;
  for (const d of store.defects.value) {
    if (d.severity === 'error') errors++;
    else warnings++;
  }
  return { errors, warnings };
});

export function checksBadge(): { errors: number; warnings: number } {
  return checkCounts.value;
}

export function runAllChecks(): Defect[] {
  const d = store.active.peek();
  const t = store.tree.peek();
  if (!d || !t || !d.doc.check) {
    store.defects.value = [];
    return [];
  }
  const out: Defect[] = [];
  for (const f of t.frames) {
    try {
      for (const x of d.doc.check(f).defects ?? []) out.push({ ...x, id: `${f}:${x.id}` });
    } catch {}
  }
  store.defects.value = out;
  return out;
}

let started = false;

export function startChecks(): () => void {
  if (started) return () => {};
  started = true;
  let timer: ReturnType<typeof setTimeout> | null = null;
  const stop = effect(() => {
    store.version.value;
    store.activeKey.value;
    store.tree.value;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      runAllChecks();
    }, 250);
  });
  return () => {
    stop();
    if (timer) clearTimeout(timer);
    started = false;
  };
}

function applyFix(d: D): void {
  const props = fixProps(d);
  const ref = targetOf(d);
  if (!props || !ref) return;
  const op = (ref.sub ? { op: 'set', id: ref.id, sub: ref.sub, props } : { op: 'set', id: ref.id, props }) as Op;
  const res = store.apply([op], { select: [ref] });
  if (res.ok) toast(`Fixed ${d.check}: ${Object.entries(props).map(([k, v]) => `${k}=${v}`).join(' ')}`, { kind: 'success' });
  else toast(res.errors[0]?.message ?? 'The fix did not apply', { kind: 'error' });
}

function focus(d: D): void {
  const ref = targetOf(d);
  if (ref) store.select([ref]);
  store.zoomToDefect(d as Defect);
}

function Row({ d, active }: { d: D; active: boolean }) {
  const can = !!fixProps(d) && !!targetOf(d);
  const ft = fixText(d);
  return (
    <div
      class={`up-defect ${active ? 'is-active' : ''} sev-${d.severity}`}
      role="button"
      tabIndex={0}
      data-defect={d.id}
      onClick={() => focus(d)}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') {
          e.preventDefault();
          focus(d);
        }
      }}
      onPointerEnter={() => {
        const r = targetOf(d);
        if (r) store.setHover(r);
      }}
      onPointerLeave={() => store.setHover(null)}
    >
      <Icon name={d.severity === 'error' ? 'octagon-alert' : 'triangle-alert'} size={14} class="up-defect-icon" />
      <div class="up-defect-main">
        <div class="up-defect-top">
          <span class="up-defect-name">{d.check}</span>
          {can && (
            <Button
              size="sm"
              variant="secondary"
              icon="wand-sparkles"
              class="up-defect-fix"
              tip={ft ?? 'Apply the suggested change'}
              onClick={(e) => {
                e.stopPropagation();
                applyFix(d);
              }}
            >
              Fix
            </Button>
          )}
        </div>
        <p class="up-defect-msg">{d.message}</p>
        {ft && !can && <p class="up-defect-hint">{ft}</p>}
        <span class="up-defect-path up-mono">
          {d.path}
          {d.line ? `:${d.line}` : ''}
        </span>
      </div>
    </div>
  );
}

export function ChecksPanel() {
  const list = store.defects.value as D[];
  const active = store.activeDefect.value;
  const c = checkCounts.value;
  const errors = list.filter((d) => d.severity === 'error');
  const warnings = list.filter((d) => d.severity !== 'error');
  if (!store.active.value) return <div class="up-panel-empty">Open a document to check it</div>;
  return (
    <div class="up-checks">
      <div class="up-checks-head">
        <span class={`up-checks-sum ${c.errors ? 'is-error' : ''}`}>
          <Icon name="octagon-alert" size={14} />
          <span class="up-num">{c.errors}</span>
        </span>
        <span class={`up-checks-sum ${c.warnings ? 'is-warning' : ''}`}>
          <Icon name="triangle-alert" size={14} />
          <span class="up-num">{c.warnings}</span>
        </span>
        <span class="up-checks-spacer" />
        <Button
          icon="refresh-cw"
          tip="Run checks again"
          onClick={() => {
            const n = runAllChecks().length;
            toast(n ? `${n} issues` : 'All checks pass', { kind: n ? 'info' : 'success', ms: 1600 });
          }}
        />
      </div>
      <div class="up-checks-body">
        {!list.length && (
          <div class="up-checks-clear">
            <span class="up-checks-clear-icon">
              <Icon name="circle-check" size={22} />
            </span>
            <strong>All checks pass</strong>
            <span>Touch targets, contrast, overflow, clipping and text fit look right on every screen of this page.</span>
          </div>
        )}
        {errors.length > 0 && (
          <section class="up-checks-group">
            <h4>Errors · {errors.length}</h4>
            {errors.map((d) => (
              <Row d={d} active={active === d.id} />
            ))}
          </section>
        )}
        {warnings.length > 0 && (
          <section class="up-checks-group">
            <h4>Warnings · {warnings.length}</h4>
            {warnings.map((d) => (
              <Row d={d} active={active === d.id} />
            ))}
          </section>
        )}
      </div>
    </div>
  );
}
