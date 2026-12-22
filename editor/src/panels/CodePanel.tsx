import { signal } from '@preact/signals';
import { useEffect, useMemo, useState } from 'preact/hooks';
import { store } from '../state/store';
import type { AstNode } from '../state/types';
import { printNode, dedent } from '../state/print';
import { Button, Icon, Segmented, toast } from '../ui';
import { lex, langOf, lines } from './highlight';
import { runCode } from './actions';
import './code.css';

export type Target = 'up' | 'html' | 'react' | 'swiftui';

export const codeTarget = signal<Target>('up');
export const codeWrap = signal(true);

const TARGETS: { value: Target; label: string }[] = [
  { value: 'up', label: '.up' },
  { value: 'html', label: 'HTML' },
  { value: 'react', label: 'React' },
  { value: 'swiftui', label: 'SwiftUI' },
];

export function upSource(id: number, sub: string | null = null): string | null {
  const info = store.node(id, sub) as (Record<string, unknown> & { source?: string; ast?: AstNode }) | null;
  if (!info) return null;
  if (typeof info.source === 'string' && info.source.trim()) return dedent(info.source);
  if (info.ast && typeof info.ast === 'object') return printNode(info.ast).replace(/\n$/, '');
  const kids = info.children as unknown;
  const node: AstNode = {
    kind: String(info.kind),
    name: (info.name as string | null) ?? null,
    content: (info.content as string | null) ?? null,
    props: (info.props as [string, string][]) ?? [],
    children: Array.isArray(kids) && kids.length && typeof kids[0] === 'object' ? (kids as AstNode[]) : [],
  };
  return printNode(node).replace(/\n$/, '');
}

export interface CodeFile {
  path: string;
  text: string;
}

export function codeFor(target: Target): { node: number | null; label: string; files: CodeFile[]; unsupported: boolean; pending?: Promise<void> } {
  const sel = store.selection.value[0];
  if (target === 'up') {
    if (!sel) return { node: null, label: '', files: [], unsupported: false };
    const n = store.rnode(sel);
    const label = n?.name ?? n?.kind ?? '';
    if (sel.sub) {
      const top = store.node(sel.id);
      const src = upSource(sel.id);
      return { node: sel.id, label: top?.name ?? label, files: src ? [{ path: `${top?.name ?? 'instance'}.up`, text: src }] : [], unsupported: false };
    }
    const src = upSource(sel.id);
    return { node: sel.id, label, files: src ? [{ path: `${label || 'selection'}.up`, text: src }] : [], unsupported: false };
  }
  const top = sel ? store.topFrameOf(sel) : null;
  const node = top?.id ?? sel?.id ?? null;
  if (node == null) return { node: null, label: '', files: [], unsupported: false };
  const res = store.exportCode(node, target);
  const label = top?.name ?? store.rnode({ id: node })?.name ?? 'screen';
  return { node, label, files: res?.files ?? [], unsupported: !res || !res.files.length, pending: res?.pending };
}

function CodeView({ file }: { file: CodeFile }) {
  const rows = useMemo(() => lines(lex(file.text, langOf(file.path))), [file.text, file.path]);
  const width = String(rows.length).length;
  return (
    <div class={`up-code-view ${codeWrap.value ? 'is-wrap' : ''}`} style={{ '--gutter': `${width}ch` }}>
      <pre class="up-code-pre" aria-label={file.path}>
        {rows.map((r, i) => (
          <div class="up-code-line">
            <span class="up-code-ln">{i + 1}</span>
            <span class="up-code-src">
              {r.length ? r.map((t) => (t.t === 'plain' ? t.v : <span class={`tk-${t.t}`}>{t.v}</span>)) : '\u200b'}
            </span>
          </div>
        ))}
      </pre>
    </div>
  );
}

async function copy(text: string, what: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text);
    toast(`Copied ${what}`, { kind: 'success', ms: 1600 });
  } catch {
    toast('The browser blocked the clipboard', { kind: 'error' });
  }
}

export function CodePanel() {
  const target = codeTarget.value;
  const [tick, setTick] = useState(0);
  const v = store.version.value;
  const sel = store.selection.value;
  useEffect(() => {
    const t = setTimeout(() => setTick((x) => x + 1), 150);
    return () => clearTimeout(t);
  }, [v]);
  const code = useMemo(() => codeFor(target), [target, tick, sel, store.activeKey.value]);
  useEffect(() => {
    let live = true;
    void code.pending?.then(() => live && setTick((x) => x + 1));
    return () => {
      live = false;
    };
  }, [code]);
  const [fileIdx, setFileIdx] = useState(0);
  const file = code.files[Math.min(fileIdx, code.files.length - 1)];
  return (
    <div class="up-code">
      <div class="up-code-head">
        <Segmented value={target} options={TARGETS} onChange={(t) => ((codeTarget.value = t), setFileIdx(0))} full label="Code target" />
      </div>
      {!sel.length ? (
        <div class="up-code-empty">
          <Icon name="code" size={20} />
          <strong>Select a layer</strong>
          <span>{target === 'up' ? 'Its .up source shows here, the same text an agent writes.' : 'The screen that holds it is exported here.'}</span>
        </div>
      ) : code.unsupported ? (
        <div class="up-code-empty">
          <Icon name="file-code" size={20} />
          <strong>{TARGETS.find((t) => t.value === target)?.label} export is not in this build yet</strong>
          <span>From a terminal:</span>
          <code class="up-code-cmd">underpaint export FILE --screen {code.label || 'S'} --to {target}</code>
        </div>
      ) : (
        <>
          <div class="up-code-bar">
            {code.files.length > 1 ? (
              <div class="up-code-files" role="tablist">
                {code.files.map((f, i) => (
                  <button type="button" role="tab" aria-selected={f === file} class={`up-code-file ${f === file ? 'is-on' : ''}`} onClick={() => setFileIdx(i)}>
                    {f.path.split('/').pop()}
                  </button>
                ))}
              </div>
            ) : (
              <span class="up-code-name up-mono">{file?.path.split('/').pop()}</span>
            )}
            <span class="up-code-actions">
              <Button icon="wrap-text" tip={codeWrap.value ? 'Do not wrap lines' : 'Wrap long lines'} active={codeWrap.value} onClick={() => (codeWrap.value = !codeWrap.value)} />
              {target === 'html' && <Button icon="play" tip="Open in a new tab" onClick={() => runCode()} />}
              {file && <Button icon="copy" tip="Copy" kbd="shift+mod+c" onClick={() => copy(file.text, file.path.split('/').pop() ?? 'code')} />}
            </span>
          </div>
          {file && <CodeView file={file} />}
        </>
      )}
    </div>
  );
}
