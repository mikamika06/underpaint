import type { Op, RenderTree, RNode, Defect, Paint, AstNode } from '../../src/state/types';
import type { CoreApi, CoreDoc, ApplyResult, UndoResult, ReplaceResult, OpenResult, NodeInfo, PageInfo, CheckReport, ExportResult } from '../../src/state/backend';

interface N {
  id: number;
  kind: string;
  name: string | null;
  content: string | null;
  props: [string, string][];
  children: N[];
}

interface Page {
  id: number;
  name: string;
  props: [string, string][];
  children: N[];
  implicit?: boolean;
}

interface Comp {
  name: string;
  params: [string, string][];
  root: N;
  when: { if: [string, string][]; sets: [string, string][] }[];
}

interface Doc {
  uses: string[];
  modes: string[];
  tokens: { name: string; values: string[] }[];
  styles: { name: string; props: [string, string][] }[];
  components: Comp[];
  pages: Page[];
  nextId: number;
}

const DEVICES: Record<string, [number, number]> = {
  iphone: [393, 852],
  'iphone-se': [375, 667],
  'iphone-max': [430, 932],
  android: [412, 915],
  ipad: [820, 1180],
  laptop: [1280, 832],
  desktop: [1440, 1024],
  web: [1440, 900],
};

function stripComment(line: string): string {
  let q = false;
  for (let i = 0; i < line.length - 1; i++) {
    if (line[i] === '"' && line[i - 1] !== '\\') q = !q;
    if (!q && line[i] === '/' && line[i + 1] === '/') return line.slice(0, i).replace(/\s+$/, '');
  }
  return line.replace(/\s+$/, '');
}

function tokenize(s: string): string[] {
  const out: string[] = [];
  let cur = '';
  let q = false;
  let depth = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '"' && s[i - 1] !== '\\') q = !q;
    if (!q && c === '(') depth++;
    if (!q && c === ')') depth--;
    if (!q && depth === 0 && c === ' ') {
      if (cur) out.push(cur);
      cur = '';
      continue;
    }
    cur += c;
  }
  if (cur) out.push(cur);
  return out;
}

function unquote(v: string): string {
  if (v.startsWith('"') && v.endsWith('"') && v.length >= 2) return v.slice(1, -1).replace(/\\n/g, '\n').replace(/\\"/g, '"').replace(/\\\\/g, '\\');
  return v;
}

function quote(v: string): string {
  if (v !== '' && /^[^\s"]+$/.test(v)) return v;
  return `"${v.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`;
}

function splitKV(t: string): [string, string] | null {
  const i = t.indexOf('=');
  if (i <= 0) return null;
  return [t.slice(0, i), unquote(t.slice(i + 1))];
}

class Parser {
  doc: Doc = { uses: [], modes: [], tokens: [], styles: [], components: [], pages: [], nextId: 1 };
  lines: { ind: number; text: string }[] = [];
  i = 0;

  constructor(text: string) {
    for (const raw of text.replace(/\r\n/g, '\n').split('\n')) {
      const s = stripComment(raw);
      if (!s.trim()) continue;
      this.lines.push({ ind: s.match(/^ */)![0].length, text: s.trim() });
    }
  }

  id(): number {
    return this.doc.nextId++;
  }

  node(text: string): N {
    const t = tokenize(text);
    const n: N = { id: this.id(), kind: t[0], name: null, content: null, props: [], children: [] };
    let k = 1;
    if (t[k] && !t[k].includes('=') && !t[k].startsWith('"')) n.name = t[k++];
    if (t[k] && t[k].startsWith('"')) n.content = unquote(t[k++]);
    for (; k < t.length; k++) {
      const kv = splitKV(t[k]);
      if (kv) n.props.push(kv);
    }
    return n;
  }

  children(ind: number): N[] {
    const out: N[] = [];
    while (this.i < this.lines.length && this.lines[this.i].ind > ind) {
      const l = this.lines[this.i++];
      const n = this.node(l.text);
      n.children = this.children(l.ind);
      out.push(n);
    }
    return out;
  }

  parse(): Doc {
    let implicit: Page | null = null;
    while (this.i < this.lines.length) {
      const l = this.lines[this.i++];
      const t = tokenize(l.text);
      if (t[0] === 'use') this.doc.uses.push(unquote(t[1] ?? ''));
      else if (t[0] === 'tokens') {
        const m = t.slice(1).map(splitKV).find((kv) => kv && kv[0] === 'modes');
        if (m) this.doc.modes = m[1].split(',');
        while (this.i < this.lines.length && this.lines[this.i].ind > l.ind) {
          const tt = tokenize(this.lines[this.i++].text);
          this.doc.tokens.push({ name: tt[0], values: tt.slice(1) });
        }
      } else if (t[0] === 'styles') {
        while (this.i < this.lines.length && this.lines[this.i].ind > l.ind) {
          const tt = tokenize(this.lines[this.i++].text);
          this.doc.styles.push({ name: tt[0], props: tt.slice(1).map(splitKV).filter((x): x is [string, string] => !!x) });
        }
      } else if (t[0] === 'component') {
        const c: Comp = { name: t[1], params: t.slice(2).map(splitKV).filter((x): x is [string, string] => !!x), root: null as unknown as N, when: [] };
        while (this.i < this.lines.length && this.lines[this.i].ind > l.ind) {
          const cl = this.lines[this.i++];
          if (cl.text.startsWith('when ')) {
            const w = { if: tokenize(cl.text).slice(1).map(splitKV).filter((x): x is [string, string] => !!x), sets: [] as [string, string][] };
            while (this.i < this.lines.length && this.lines[this.i].ind > cl.ind) {
              w.sets.push(...tokenize(this.lines[this.i++].text).map(splitKV).filter((x): x is [string, string] => !!x));
            }
            c.when.push(w);
          } else {
            const n = this.node(cl.text);
            n.children = this.children(cl.ind);
            c.root = n;
          }
        }
        this.doc.components.push(c);
      } else if (t[0] === 'page') {
        const p: Page = { id: this.id(), name: unquote(t[1] ?? 'Page'), props: t.slice(2).map(splitKV).filter((x): x is [string, string] => !!x), children: [] };
        p.children = this.children(l.ind);
        this.doc.pages.push(p);
      } else {
        if (!implicit) {
          implicit = { id: this.id(), name: 'Page 1', props: [], children: [], implicit: true };
          this.doc.pages.push(implicit);
        }
        const n = this.node(l.text);
        n.children = this.children(l.ind);
        implicit.children.push(n);
      }
    }
    if (!this.doc.pages.length) this.doc.pages.push({ id: this.id(), name: 'Page 1', props: [], children: [], implicit: true });
    return this.doc;
  }
}

function printNode(n: N, ind: number): string {
  const parts = [n.kind];
  if (n.name) parts.push(n.name);
  if (n.content != null) parts.push(`"${n.content.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n')}"`);
  for (const [k, v] of n.props) parts.push(`${k}=${quote(v)}`);
  return '  '.repeat(ind) + parts.join(' ') + '\n' + n.children.map((c) => printNode(c, ind + 1)).join('');
}

function printDoc(d: Doc): string {
  const out: string[] = [];
  for (const u of d.uses) out.push(`use "${u}"\n`);
  if (d.tokens.length) {
    let s = d.modes.length ? `tokens modes=${d.modes.join(',')}\n` : 'tokens\n';
    const w = Math.max(...d.tokens.map((t) => t.name.length));
    for (const t of d.tokens) s += `  ${t.name.padEnd(w)}  ${t.values.join('  ')}\n`;
    out.push(s);
  }
  if (d.styles.length) out.push('styles\n' + d.styles.map((s) => `  ${s.name} ${s.props.map(([k, v]) => `${k}=${quote(v)}`).join(' ')}\n`).join(''));
  for (const c of d.components) {
    let s = `component ${c.name}${c.params.map(([k, v]) => ` ${k}=${quote(v)}`).join('')}\n${printNode(c.root, 1)}`;
    for (const w of c.when) s += `  when ${w.if.map(([k, v]) => `${k}=${v}`).join(' ')}\n    ${w.sets.map(([k, v]) => `${k}=${quote(v)}`).join(' ')}\n`;
    out.push(s);
  }
  for (const p of d.pages) {
    if (p.implicit && d.pages.length === 1) out.push(p.children.map((c) => printNode(c, 0)).join(''));
    else out.push(`page ${quote(p.name)}${p.props.map(([k, v]) => ` ${k}=${quote(v)}`).join('')}\n` + p.children.map((c) => printNode(c, 1)).join(''));
  }
  return out.join('\n');
}

function clone<T>(x: T): T {
  return JSON.parse(JSON.stringify(x));
}

function get(n: { props: [string, string][] }, k: string): string | null {
  for (let i = n.props.length - 1; i >= 0; i--) if (n.props[i][0] === k) return n.props[i][1];
  return null;
}

function setProp(n: { props: [string, string][] }, k: string, v: string | null): void {
  const i = n.props.findIndex((p) => p[0] === k);
  if (v == null) {
    if (i >= 0) n.props.splice(i, 1);
  } else if (i >= 0) n.props[i] = [k, v];
  else n.props.push([k, v]);
}

const LAYOUT_KINDS: Record<string, string> = { row: 'row', col: 'col', stack: 'stack', grid: 'grid', free: 'none', screen: 'col', frame: 'col' };

class MockDoc implements CoreDoc {
  doc: Doc;
  opened: OpenResult;
  undos: { d: Doc; merge: string | null }[] = [];
  redos: Doc[] = [];
  lastMerge: string | null = null;
  boxes = new Map<number, { x: number; y: number; w: number; h: number }>();
  parents = new Map<number, number | null>();

  constructor(text: string) {
    this.doc = new Parser(text).parse();
    this.opened = { ok: true, pages: this.pages(), errors: [] };
  }

  json(): unknown {
    const d = this.doc;
    return {
      version: 2,
      uses: d.uses.map((path) => ({ path })),
      tokens: { modes: d.modes, items: d.tokens },
      styles: { items: d.styles },
      components: d.components.map((c) => ({ name: c.name, params: c.params, root: c.root, when: c.when.map((w) => ({ if: w.if })) })),
      pages: d.pages.map((p) => ({ id: p.id, name: p.name, props: p.props })),
    };
  }

  pages(): PageInfo[] {
    return this.doc.pages.map((p) => ({ id: p.id, name: p.name }));
  }

  private walk(f: (n: N, parent: N | Page, page: Page) => boolean | void): void {
    const rec = (list: N[], parent: N | Page, page: Page): boolean => {
      for (const n of list) {
        if (f(n, parent, page)) return true;
        if (rec(n.children, n, page)) return true;
      }
      return false;
    };
    for (const p of this.doc.pages) if (rec(p.children, p, p)) return;
  }

  private find(id: number): { n: N; parent: N | Page; page: Page } | null {
    let r: { n: N; parent: N | Page; page: Page } | null = null;
    this.walk((n, parent, page) => {
      if (n.id === id) {
        r = { n, parent, page };
        return true;
      }
    });
    return r;
  }

  private container(id: number): N | Page | null {
    return this.doc.pages.find((p) => p.id === id) ?? this.find(id)?.n ?? null;
  }

  private parseSource(src: string): N[] {
    const p = new Parser(src);
    p.doc.nextId = this.doc.nextId;
    const nodes = p.children(-1);
    this.doc.nextId = p.doc.nextId;
    return nodes;
  }

  private fromAst(a: AstNode): N {
    return { id: this.doc.nextId++, kind: a.kind, name: a.name ?? null, content: a.content ?? null, props: a.props.map((x) => [x[0], x[1]] as [string, string]), children: (a.children ?? []).map((c) => this.fromAst(c)) };
  }

  apply(ops: Op[], merge?: string | null): ApplyResult {
    const before = clone(this.doc);
    const changed: number[] = [];
    const inserted: number[] = [];
    const errors: { message: string; op?: number }[] = [];
    ops.forEach((op, i) => {
      try {
        const o = op as Op & { id?: number; sub?: string | null };
        switch (op.op) {
          case 'set': {
            const page = this.doc.pages.find((p) => p.id === o.id);
            const target = page ?? this.find(o.id!)?.n;
            if (!target) throw new Error(`no node with id ${o.id}`);
            const pre = o.sub ? o.sub.replace(/\//g, '.') + '.' : '';
            const kind = (op as { kind?: string }).kind;
            if (kind && !page) (target as N).kind = kind;
            for (const [k, v] of Object.entries(op.props)) {
              if (!pre && k === 'content' && !page) (target as N).content = v;
              else setProp(target, pre + k, v == null ? null : String(v));
            }
            changed.push(o.id!);
            break;
          }
          case 'text': {
            const f = this.find(o.id!);
            if (!f) throw new Error(`no node with id ${o.id}`);
            if (o.sub) setProp(f.n, o.sub.replace(/\//g, '.') + '.text', op.value);
            else f.n.content = op.value;
            changed.push(o.id!);
            break;
          }
          case 'rename': {
            const page = this.doc.pages.find((p) => p.id === o.id);
            if (page) page.name = op.name;
            else {
              const f = this.find(o.id!);
              if (!f) throw new Error(`no node with id ${o.id}`);
              if (op.name && !/^[A-Za-z_][\w-]*$/.test(op.name)) throw new Error(`\`${op.name}\` is not a valid name; names use letters, digits, - and _`);
              f.n.name = op.name || null;
            }
            changed.push(o.id!);
            break;
          }
          case 'delete': {
            const page = this.doc.pages.findIndex((p) => p.id === o.id);
            if (page >= 0) {
              if (this.doc.pages.length === 1) throw new Error('the last page cannot be deleted');
              this.doc.pages.splice(page, 1);
            } else {
              const f = this.find(o.id!);
              if (!f) throw new Error(`no node with id ${o.id}`);
              f.parent.children.splice(f.parent.children.indexOf(f.n), 1);
            }
            changed.push(o.id!);
            break;
          }
          case 'move': {
            const f = this.find(o.id!);
            if (!f) throw new Error(`no node with id ${o.id}`);
            const dest = this.container(Number(op.parent));
            if (!dest) throw new Error(`no parent ${op.parent}`);
            let x: N | Page | null = dest;
            while (x && 'kind' in x) {
              if (x.id === f.n.id) throw new Error('cannot move a node into itself');
              x = this.find(x.id)?.parent ?? null;
            }
            const from = f.parent.children.indexOf(f.n);
            f.parent.children.splice(from, 1);
            const at = op.index < 0 || op.index > dest.children.length ? dest.children.length : op.index;
            dest.children.splice(at, 0, f.n);
            changed.push(o.id!);
            break;
          }
          case 'insert': {
            const dest = this.container(Number(op.parent));
            if (!dest) throw new Error(`no parent ${op.parent}`);
            const nodes = op.source ? this.parseSource(op.source) : op.node ? [this.fromAst(op.node)] : [];
            const at = op.index < 0 || op.index > dest.children.length ? dest.children.length : op.index;
            dest.children.splice(at, 0, ...nodes);
            for (const n of nodes) {
              inserted.push(n.id);
              changed.push(n.id);
            }
            break;
          }
          case 'token': {
            const t = this.doc.tokens.find((x) => x.name === op.name);
            const mi = op.mode ? this.doc.modes.indexOf(op.mode) : 0;
            if (op.mode && mi < 0) throw new Error(`no mode ${op.mode}`);
            if (t) {
              while (t.values.length <= mi) t.values.push(t.values[0]);
              t.values[mi] = op.value;
            } else this.doc.tokens.push({ name: op.name, values: [op.value] });
            break;
          }
          case 'page.add': {
            const id = this.doc.nextId++;
            this.doc.pages.forEach((p) => (p.implicit = false));
            this.doc.pages.push({ id, name: op.name, props: [], children: [] });
            changed.push(id);
            inserted.push(id);
            break;
          }
          case 'page.rename': {
            const p = this.doc.pages.find((x) => x.id === op.id);
            if (!p) throw new Error(`no page ${op.id}`);
            p.name = op.name;
            p.implicit = false;
            changed.push(op.id);
            break;
          }
          case 'page.delete': {
            if (this.doc.pages.length === 1) throw new Error('the last page cannot be deleted');
            this.doc.pages = this.doc.pages.filter((p) => p.id !== op.id);
            changed.push(op.id);
            break;
          }
          default:
            throw new Error(`the mock core does not support ${op.op}`);
        }
      } catch (e) {
        errors.push({ message: (e as Error).message, op: i });
      }
    });
    if (errors.length) {
      this.doc = before;
      return { ok: false, changed: [], errors };
    }
    if (!(merge && merge === this.lastMerge && this.undos.length)) this.undos.push({ d: before, merge: merge ?? null });
    this.redos = [];
    this.lastMerge = merge ?? null;
    return { ok: true, changed, errors, inserted };
  }

  undo(): UndoResult {
    const u = this.undos.pop();
    if (u) {
      this.redos.push(clone(this.doc));
      this.doc = u.d;
    }
    this.lastMerge = null;
    return { ok: !!u, can_undo: this.undos.length > 0, can_redo: this.redos.length > 0 };
  }

  redo(): UndoResult {
    const r = this.redos.pop();
    if (r) {
      this.undos.push({ d: clone(this.doc), merge: null });
      this.doc = r;
    }
    this.lastMerge = null;
    return { ok: !!r, can_undo: this.undos.length > 0, can_redo: this.redos.length > 0 };
  }

  canUndo(): boolean {
    return this.undos.length > 0;
  }

  canRedo(): boolean {
    return this.redos.length > 0;
  }

  replace(text: string): ReplaceResult {
    const old = new Set<number>();
    this.walk((n) => void old.add(n.id));
    this.undos.push({ d: clone(this.doc), merge: null });
    this.doc = new Parser(text).parse();
    const now = new Set<number>();
    this.walk((n) => void now.add(n.id));
    return { ok: true, new: [...now].filter((i) => !old.has(i)), removed: [...old].filter((i) => !now.has(i)) };
  }

  text(): string {
    return printDoc(this.doc);
  }

  private tokenValue(v: string, mode: string | null): string {
    let depth = 0;
    while (v.startsWith('$') && depth++ < 8) {
      const t = this.doc.tokens.find((x) => x.name === v.slice(1));
      if (!t) break;
      const mi = mode ? Math.max(0, this.doc.modes.indexOf(mode)) : 0;
      v = t.values[mi] ?? t.values[0];
    }
    return v;
  }

  private resolved(n: N, mode: string | null): Record<string, string> {
    const r: Record<string, string> = {};
    for (const [k, v] of n.props) r[k] = v.split(/(\$[\w.]+)/).map((p) => (p.startsWith('$') ? this.tokenValue(p, mode) : p)).join('');
    return r;
  }

  node(id: number, sub?: string | null): NodeInfo | null {
    const page = this.doc.pages.find((p) => p.id === id);
    if (page) return { id, sub: null, kind: 'page', name: page.name, content: null, props: page.props, children: page.children.map((c) => c.id) };
    const f = this.find(id);
    if (!f) return null;
    const b = this.boxes.get(id);
    return {
      id,
      sub: sub ?? null,
      kind: f.n.kind,
      name: f.n.name,
      content: f.n.content,
      props: f.n.props.map((p) => [p[0], p[1]] as [string, string]),
      resolved: this.resolved(f.n, null),
      box: b ? { x: b.x, y: b.y, w: b.w, h: b.h } : undefined,
      children: f.n.children.map((c) => c.id),
      parent: 'kind' in f.parent ? f.parent.id : null,
    } as NodeInfo;
  }

  private paint(v: string | null, mode: string | null): Paint[] {
    if (!v) return [];
    return v.split(';').map((part) => {
      const s = this.tokenValue(part.trim(), mode);
      const m = /^linear\((\d+),(.*)\)$/.exec(s);
      if (m) {
        const stops = m[2].split(',').map((x, i, a) => [i / Math.max(1, a.length - 1), hex8(this.tokenValue(x.trim().split(' ')[0], mode))] as [number, string]);
        return { t: 'linear', angle: +m[1], stops } as Paint;
      }
      return { t: 'solid', c: hex8(s) } as Paint;
    });
  }

  renderTree(pageId: number, mode?: string | null): RenderTree {
    const md = mode ?? null;
    const page = this.doc.pages.find((p) => p.id === pageId) ?? this.doc.pages[0];
    const nodes: RNode[] = [];
    const frames: number[] = [];
    this.boxes.clear();
    let cursor = 0;
    const size = (n: N, availW: number, availH: number): { w: number; h: number } => {
      const sw = get(n, 'w');
      const sh = get(n, 'h');
      const dev = get(n, 'device');
      const fs = num(this.tokenValue(get(n, 'size') ?? '15', md), 15);
      if (n.kind === 'text' || n.kind === 'span') {
        const txt = n.content ?? '';
        const tw = Math.min(txt.length * fs * 0.54, sw === 'fill' ? availW : 9999);
        const lines = sw === 'fill' || num(sw ?? '', 0) ? Math.max(1, Math.ceil((txt.length * fs * 0.54) / Math.max(1, sw === 'fill' ? availW : num(sw ?? '', availW)))) : 1;
        const lh = num(get(n, 'lh') ?? '', Math.round(fs * 1.4));
        return { w: sw === 'fill' ? availW : num(sw ?? '', tw), h: num(sh ?? '', lines * lh) };
      }
      if (n.kind === 'icon') {
        const s = num(get(n, 'size') ?? '', 20);
        return { w: s, h: s };
      }
      if (dev && DEVICES[dev]) return { w: num(sw ?? '', DEVICES[dev][0]), h: num(sh ?? '', DEVICES[dev][1]) };
      const kids = this.measureKids(n, availW, size);
      return {
        w: sw === 'fill' ? availW : num(this.tokenValue(sw ?? '', md), kids.w),
        h: sh === 'fill' ? availH : num(this.tokenValue(sh ?? '', md), kids.h),
      };
    };
    const place = (n: N, parent: number | null, x: number, y: number, w: number, h: number, path: string) => {
      this.boxes.set(n.id, { x, y, w, h });
      this.parents.set(n.id, parent);
      const isInst = /^[A-Z]/.test(n.kind);
      const fill = get(n, 'fill') ?? (n.kind === 'screen' ? '#FFFFFF' : isInst ? '$accent' : null);
      const stroke = get(n, 'stroke');
      const radius = num(this.tokenValue(get(n, 'radius') ?? '0', md), 0);
      const rn: RNode = {
        id: n.id,
        sub: null,
        parent,
        end: 0,
        path,
        kind: n.kind,
        name: n.name,
        m: [1, 0, 0, 1, x, y],
        w,
        h,
        bbox: [x, y, w, h],
        visible: get(n, 'visible') !== 'false',
        opacity: num(get(n, 'opacity') ?? '', 1),
        blend: get(n, 'blend') ?? 'normal',
        clip: get(n, 'clip') === 'true' || n.kind === 'screen',
        radius: [radius, radius, radius, radius],
        fills: n.kind === 'text' ? [] : this.paint(fill, md),
        strokes: stroke ? [{ paint: { t: 'solid', c: hex8(this.tokenValue(stroke.split(',').pop()!, md)) }, w: num(stroke.split(',')[0], 1), align: 'inside', dash: [], sides: 'all' }] : [],
        effects: [],
        shape: null,
        text: null,
        image: null,
        component: null,
        instance: isInst ? { of: n.kind, props: Object.fromEntries(n.props) } : null,
        layout: LAYOUT_KINDS[n.kind] ? { dir: get(n, 'layout') ?? LAYOUT_KINDS[n.kind], gap: num(get(n, 'gap') ?? '', 0), pad: pads(n) } : null,
      };
      nodes.push(rn);
      const fin = () => (rn.end = nodes.length);
      if (isInst) return fin();
      const dir = get(n, 'layout') ?? LAYOUT_KINDS[n.kind] ?? 'col';
      const [pt, pr, pb, pl] = pads(n);
      const gap = num(this.tokenValue(get(n, 'gap') ?? '0', md), 0);
      let cx = x + pl;
      let cy = y + pt;
      const iw = w - pl - pr;
      const ih = h - pt - pb;
      const counts = new Map<string, number>();
      for (const c of n.children) {
        const s = size(c, dir === 'row' ? iw / Math.max(1, n.children.length) : iw, ih);
        const key = c.name ?? `${c.kind}`;
        const k = (counts.get(key) ?? 0) + 1;
        counts.set(key, k);
        const cp = `${path}/${c.name ?? `${c.kind}#${k}`}`;
        if (dir === 'none' || dir === 'stack') place(c, n.id, x + num(get(c, 'x') ?? '', pl), y + num(get(c, 'y') ?? '', pt), s.w, s.h, cp);
        else if (dir === 'row') {
          place(c, n.id, cx, cy, s.w, s.h, cp);
          cx += s.w + gap;
        } else {
          place(c, n.id, cx, cy, s.w, s.h, cp);
          cy += s.h + gap;
        }
      }
      fin();
    };
    for (const top of page.children) {
      const s = size(top, 393, 852);
      const x = num(get(top, 'x') ?? '', cursor);
      const y = num(get(top, 'y') ?? '', 0);
      cursor = Math.max(cursor, x + s.w + 80);
      frames.push(top.id);
      place(top, null, x, y, s.w, s.h, top.name ?? top.kind);
    }
    return { page: page.id, bg: hex8(get(page, 'bg') ?? '#E9E9EC'), frames, nodes, fonts: [], diags: [] };
  }

  private measureKids(n: N, availW: number, size: (n: N, w: number, h: number) => { w: number; h: number }): { w: number; h: number } {
    const dir = get(n, 'layout') ?? LAYOUT_KINDS[n.kind] ?? 'col';
    const [pt, pr, pb, pl] = pads(n);
    const gap = num(get(n, 'gap') ?? '0', 0);
    let w = 0;
    let h = 0;
    n.children.forEach((c, i) => {
      const s = size(c, availW - pl - pr, 0);
      if (dir === 'row') {
        w += s.w + (i ? gap : 0);
        h = Math.max(h, s.h);
      } else {
        h += s.h + (i ? gap : 0);
        w = Math.max(w, s.w);
      }
    });
    return { w: w + pl + pr, h: h + pt + pb };
  }

  check(node?: number | null): CheckReport {
    const defects: Defect[] = [];
    let k = 0;
    this.walk((n) => {
      const b = this.boxes.get(n.id);
      if (!b) return;
      const role = get(n, 'role');
      if (role === 'button' || role === 'link' || role === 'input') {
        if (b.h < 44 || b.w < 44) {
          const def = { id: `D${++k}`, check: 'touch-target', severity: 'error' as const, path: this.pathOf(n.id), line: 0, rect: [b.x, b.y, b.w, b.h] as [number, number, number, number], message: `${Math.round(b.w)}x${Math.round(b.h)} is smaller than the 44x44 target`, fix: `set ${b.w < 44 ? 'w=44 ' : ''}${b.h < 44 ? 'h=44' : ''}`.trim() + ' (or minw/minh) on it' };
          (def as Defect & { node?: unknown }).node = { id: n.id, sub: null };
          defects.push(def);
        }
      }
      if (n.kind === 'text') {
        const pid = this.parents.get(n.id);
        const pb = pid != null ? this.boxes.get(pid) : null;
        if (pb && b.x + b.w > pb.x + pb.w + 0.5) {
          const def = { id: `D${++k}`, check: 'overflow', severity: 'error' as const, path: this.pathOf(n.id), line: 0, rect: [b.x, b.y, b.w, b.h] as [number, number, number, number], message: `text is ${Math.round(b.x + b.w - pb.x - pb.w)} px wider than its parent`, fix: 'let the text wrap (w=fill)' };
          (def as Defect & { node?: unknown }).node = { id: n.id, sub: null };
          defects.push(def);
        }
        const c = get(n, 'color');
        if (c && /^#[89A-F]/i.test(this.tokenValue(c, null))) {
          const def = { id: `D${++k}`, check: 'contrast', severity: 'warning' as const, path: this.pathOf(n.id), line: 0, rect: [b.x, b.y, b.w, b.h] as [number, number, number, number], message: 'contrast 2.9:1 is below 4.5:1 for body text', fix: 'use color=#5B6475' };
          (def as Defect & { node?: unknown }).node = { id: n.id, sub: null };
          defects.push(def);
        }
      }
    });
    void node;
    return { defects };
  }

  private pathOf(id: number): string {
    const parts: string[] = [];
    let cur: number | null | undefined = id;
    while (cur != null) {
      const f = this.find(cur);
      if (!f) break;
      parts.unshift(f.n.name ?? f.n.kind);
      cur = 'kind' in f.parent ? f.parent.id : null;
    }
    return parts.join('/');
  }

  exportCode(node: number, target: string): ExportResult {
    const f = this.find(node);
    const name = f?.n.name ?? 'Screen';
    const html = (n: N, ind: number): string => {
      const pad = '  '.repeat(ind);
      const cls = n.name ?? n.kind;
      if (n.kind === 'text') return `${pad}<p class="${cls}">${n.content ?? ''}</p>\n`;
      if (n.kind === 'icon') return `${pad}<svg class="icon" aria-hidden="true"><use href="#${n.content}"/></svg>\n`;
      return `${pad}<div class="${cls}">\n${n.children.map((c) => html(c, ind + 1)).join('')}${pad}</div>\n`;
    };
    const jsx = (n: N, ind: number): string => {
      const pad = '  '.repeat(ind);
      if (n.kind === 'text') return `${pad}<p className="text-[15px] text-ink">${n.content ?? ''}</p>\n`;
      if (/^[A-Z]/.test(n.kind)) return `${pad}<${n.kind}${n.content ? ` label="${n.content}"` : ''} />\n`;
      const dir = n.kind === 'row' ? 'flex-row' : 'flex-col';
      const gap = get(n, 'gap');
      return `${pad}<div className="flex ${dir}${gap ? ` gap-[${gap}px]` : ''}">\n${n.children.map((c) => jsx(c, ind + 1)).join('')}${pad}</div>\n`;
    };
    const swift = (n: N, ind: number): string => {
      const pad = '    '.repeat(ind);
      if (n.kind === 'text') return `${pad}Text("${n.content ?? ''}")\n${pad}    .font(.system(size: 15))\n`;
      const stack = n.kind === 'row' ? 'HStack' : 'VStack';
      const gap = get(n, 'gap');
      return `${pad}${stack}(alignment: .leading${gap ? `, spacing: ${gap}` : ''}) {\n${n.children.map((c) => swift(c, ind + 1)).join('')}${pad}}\n`;
    };
    if (!f) return { files: [] };
    if (target === 'react') return { files: [{ path: `src/screens/${name}.tsx`, text: `export function ${name}() {\n  return (\n${jsx(f.n, 2)}  );\n}\n` }, { path: 'src/index.css', text: '@import "tailwindcss";\n\n@theme {\n  --color-ink: #0b0b0c;\n}\n' }] };
    if (target === 'swiftui') return { files: [{ path: `${name}.swift`, text: `import SwiftUI\n\nstruct ${name}View: View {\n    var body: some View {\n${swift(f.n, 2)}    }\n}\n` }] };
    return { files: [{ path: `${name.toLowerCase()}/index.html`, text: `<!doctype html>\n<html lang="en">\n<head>\n  <meta charset="utf-8">\n  <link rel="stylesheet" href="style.css">\n</head>\n<body>\n${html(f.n, 1)}</body>\n</html>\n` }, { path: `${name.toLowerCase()}/style.css`, text: `:root {\n  --ink: #0b0b0c;\n}\n\n.${name} {\n  display: flex;\n  flex-direction: column;\n}\n` }] };
  }

  png(): Uint8Array {
    return new Uint8Array();
  }
}

function pads(n: N): [number, number, number, number] {
  const p = get(n, 'pad');
  let t = 0, r = 0, b = 0, l = 0;
  if (p) {
    const v = p.split(',').map((x) => parseFloat(x) || 0);
    if (v.length === 1) t = r = b = l = v[0];
    else if (v.length === 2) [t, r, b, l] = [v[0], v[1], v[0], v[1]];
    else if (v.length === 4) [t, r, b, l] = v as [number, number, number, number];
  }
  const px = get(n, 'px');
  const py = get(n, 'py');
  if (px) r = l = parseFloat(px) || 0;
  if (py) t = b = parseFloat(py) || 0;
  for (const [k, set] of [['pt', (v: number) => (t = v)], ['pr', (v: number) => (r = v)], ['pb', (v: number) => (b = v)], ['pl', (v: number) => (l = v)]] as const) {
    const v = get(n, k);
    if (v) set(parseFloat(v) || 0);
  }
  return [t, r, b, l];
}

function num(v: string, d: number): number {
  const n = parseFloat(v);
  return Number.isFinite(n) ? n : d;
}

function hex8(c: string): string {
  if (c === 'white') return '#FFFFFFFF';
  if (c === 'black') return '#000000FF';
  if (c === 'transparent') return '#00000000';
  let h = c.replace('#', '');
  if (h.length === 3 || h.length === 4) h = h.split('').map((x) => x + x).join('');
  if (h.length === 6) h += 'FF';
  return /^[0-9a-f]{8}$/i.test(h) ? `#${h.toUpperCase()}` : '#888888FF';
}

export function mockCore(): CoreApi {
  return {
    open(text: string): CoreDoc {
      return new MockDoc(text);
    },
    glyphPath(): string {
      return '';
    },
  };
}
