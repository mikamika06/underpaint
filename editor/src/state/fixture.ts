import type { Op, RenderTree, RNode } from './types';
import type { CoreApi, CoreDoc, ApplyResult, UndoResult, ReplaceResult, OpenResult, NodeInfo, PageInfo } from './backend';

type Snap = { nodes: RNode[]; frames: number[] };

function num(v: string | null | undefined, d: number): number {
  const n = v == null ? NaN : parseFloat(v);
  return Number.isFinite(n) ? n : d;
}

export class FixtureDoc implements CoreDoc {
  readonly opened: OpenResult;
  private nodes: RNode[];
  private frames: number[];
  private bg: string;
  private undos: { snap: Snap; merge: string | null }[] = [];
  private redos: Snap[] = [];
  private lastMerge: string | null = null;
  private nextId: number;

  constructor(tree: RenderTree) {
    this.nodes = tree.nodes;
    this.frames = tree.frames;
    this.bg = tree.bg;
    this.nextId = Math.max(0, ...tree.nodes.map((n) => n.id)) + 1;
    this.opened = { ok: true, pages: [{ id: tree.page, name: 'Page 1' }], errors: [] };
  }

  pages(): PageInfo[] {
    return this.opened.pages;
  }

  canUndo(): boolean {
    return this.undos.length > 0;
  }

  canRedo(): boolean {
    return this.redos.length > 0;
  }

  private snap(): Snap {
    return { nodes: this.nodes, frames: this.frames };
  }

  private byId(id: number): RNode | undefined {
    return this.nodes.find((n) => n.id === id && !n.sub);
  }

  private subtree(id: number): Set<number> {
    const out = new Set<number>([id]);
    for (const n of this.nodes) if (n.parent != null && out.has(n.parent)) out.add(n.id);
    return out;
  }

  private replaceNode(id: number, f: (n: RNode) => RNode): void {
    this.nodes = this.nodes.map((n) => (n.id === id && !n.sub ? f(n) : n));
  }

  private shift(ids: Set<number>, dx: number, dy: number): void {
    if (!dx && !dy) return;
    this.nodes = this.nodes.map((n) => {
      if (!ids.has(n.id)) return n;
      const m = [...n.m] as RNode['m'];
      m[4] += dx;
      m[5] += dy;
      return { ...n, m, bbox: [n.bbox[0] + dx, n.bbox[1] + dy, n.bbox[2], n.bbox[3]] };
    });
  }

  apply(ops: Op[], merge?: string | null): ApplyResult {
    const before = this.snap();
    const changed: number[] = [];
    const inserted: number[] = [];
    const errors: { message: string; op?: number }[] = [];
    ops.forEach((op, i) => {
      const id = 'id' in op ? (op.id as number) : null;
      try {
        switch (op.op) {
          case 'set': {
            const n = id != null ? this.byId(id) : undefined;
            if (!n) throw new Error(`no node ${id}`);
            const p = n.parent != null ? this.byId(n.parent) : undefined;
            const px = p ? p.m[4] : 0, py = p ? p.m[5] : 0;
            const pr = op.props;
            if ('x' in pr || 'y' in pr) {
              const nx = 'x' in pr ? px + num(pr.x, n.m[4] - px) : n.m[4];
              const ny = 'y' in pr ? py + num(pr.y, n.m[5] - py) : n.m[5];
              this.shift(this.subtree(n.id), nx - n.m[4], ny - n.m[5]);
            }
            this.replaceNode(n.id, (o) => {
              const c: RNode = { ...o };
              if ('w' in pr) c.w = num(pr.w, o.w);
              if ('h' in pr) c.h = num(pr.h, o.h);
              if ('fill' in pr) c.fills = pr.fill ? [{ t: 'solid', c: pr.fill }] : [];
              if ('opacity' in pr) c.opacity = num(pr.opacity, 1);
              if ('visible' in pr) c.visible = pr.visible !== 'false';
              if ('name' in pr) c.name = pr.name;
              if ('rotate' in pr) {
                const a = (num(pr.rotate, 0) * Math.PI) / 180;
                const cx = c.m[4] + c.w / 2, cy = c.m[5] + c.h / 2;
                const cos = Math.cos(a), sin = Math.sin(a);
                c.m = [cos, sin, -sin, cos, cx - (cos * c.w) / 2 + (sin * c.h) / 2, cy - (sin * c.w) / 2 - (cos * c.h) / 2];
              }
              c.bbox = [c.m[4], c.m[5], c.w, c.h];
              return c;
            });
            changed.push(n.id);
            break;
          }
          case 'text': {
            if (id == null || !this.byId(id)) throw new Error(`no node ${id}`);
            this.replaceNode(id, (o) => ({ ...o, name: o.name, path: o.path }));
            changed.push(id);
            break;
          }
          case 'retype': {
            if (id == null || !this.byId(id)) throw new Error(`no node ${id}`);
            this.replaceNode(id, (o) => ({ ...o, kind: op.kind }));
            changed.push(id);
            break;
          }
          case 'rename': {
            if (id == null || !this.byId(id)) throw new Error(`no node ${id}`);
            this.replaceNode(id, (o) => ({ ...o, name: op.name }));
            changed.push(id);
            break;
          }
          case 'delete': {
            if (id == null) throw new Error('no id');
            const ids = this.subtree(id);
            this.nodes = this.nodes.filter((n) => !ids.has(n.id));
            this.frames = this.frames.filter((f) => f !== id);
            changed.push(id);
            break;
          }
          case 'move': {
            if (id == null) throw new Error('no id');
            const ids = this.subtree(id);
            const moving = this.nodes.filter((n) => ids.has(n.id));
            const rest = this.nodes.filter((n) => !ids.has(n.id));
            const parent = Number(op.parent);
            const sibs = rest.filter((n) => n.parent === parent);
            const head = moving[0];
            moving[0] = { ...head, parent };
            let at: number;
            if (op.index < 0 || op.index >= sibs.length) {
              const last = sibs[sibs.length - 1];
              if (last) {
                const lastSub = this.subtreeIn(rest, last.id);
                at = Math.max(...[...lastSub].map((sid) => rest.findIndex((n) => n.id === sid))) + 1;
              } else at = rest.findIndex((n) => n.id === parent) + 1;
            } else at = rest.indexOf(sibs[op.index]);
            this.nodes = [...rest.slice(0, at), ...moving, ...rest.slice(at)];
            changed.push(id);
            break;
          }
          case 'insert': {
            const parent = Number(op.parent);
            const p = this.byId(parent);
            const nid = this.nextId++;
            const props = new Map(op.node?.props ?? []);
            const kind = op.node?.kind ?? 'rect';
            const x = num(props.get('x'), 0) + (p ? p.m[4] : 0);
            const y = num(props.get('y'), 0) + (p ? p.m[5] : 0);
            const w = num(props.get('w'), 100), h = num(props.get('h'), 100);
            const fill = props.get('fill');
            const n: RNode = {
              id: nid, sub: null, parent: p ? parent : null, end: 0, path: `${p?.path ?? ''}/${kind}`, kind, name: op.node?.name ?? null,
              m: [1, 0, 0, 1, x, y], w, h, bbox: [x, y, w, h], visible: true, opacity: 1, blend: 'normal', clip: false,
              radius: [0, 0, 0, 0], fills: fill ? [{ t: 'solid', c: fill }] : kind === 'frame' || kind === 'screen' ? [{ t: 'solid', c: '#FFFFFFFF' }] : [{ t: 'solid', c: '#D9D9D9FF' }],
              strokes: [], effects: [], shape: null, text: null, image: null, component: null, instance: null, layout: null,
            };
            if (kind === 'ellipse') n.radius = [w / 2, w / 2, w / 2, w / 2];
            if (p) {
              const ids = this.subtree(parent);
              let at = 0;
              this.nodes.forEach((m, j) => {
                if (ids.has(m.id)) at = j + 1;
              });
              this.nodes = [...this.nodes.slice(0, at), n, ...this.nodes.slice(at)];
            } else {
              this.nodes = [...this.nodes, n];
              this.frames = [...this.frames, nid];
            }
            inserted.push(nid);
            changed.push(nid);
            break;
          }
          default:
            throw new Error(`op ${op.op} is not supported by the fixture backend`);
        }
      } catch (e) {
        errors.push({ message: (e as Error).message, op: i });
      }
    });
    if (changed.length) {
      if (!(merge && merge === this.lastMerge && this.undos.length)) this.undos.push({ snap: before, merge: merge ?? null });
      if (this.undos.length > 200) this.undos.shift();
      this.redos = [];
      this.lastMerge = merge ?? null;
    }
    return { ok: errors.length === 0, changed, errors, inserted };
  }

  private subtreeIn(list: RNode[], id: number): Set<number> {
    const out = new Set<number>([id]);
    for (const n of list) if (n.parent != null && out.has(n.parent)) out.add(n.id);
    return out;
  }

  undo(): UndoResult {
    const u = this.undos.pop();
    if (u) {
      this.redos.push(this.snap());
      this.nodes = u.snap.nodes;
      this.frames = u.snap.frames;
    }
    this.lastMerge = null;
    return { ok: !!u, can_undo: this.undos.length > 0, can_redo: this.redos.length > 0 };
  }

  redo(): UndoResult {
    const r = this.redos.pop();
    if (r) {
      this.undos.push({ snap: this.snap(), merge: null });
      this.nodes = r.nodes;
      this.frames = r.frames;
    }
    this.lastMerge = null;
    return { ok: !!r, can_undo: this.undos.length > 0, can_redo: this.redos.length > 0 };
  }

  replace(text: string): ReplaceResult {
    try {
      const t = JSON.parse(text) as RenderTree;
      const old = new Set(this.nodes.map((n) => n.id));
      const now = new Set(t.nodes.map((n) => n.id));
      this.undos.push({ snap: this.snap(), merge: null });
      this.nodes = t.nodes;
      this.frames = t.frames;
      return { ok: true, new: [...now].filter((i) => !old.has(i)), removed: [...old].filter((i) => !now.has(i)) };
    } catch (e) {
      return { ok: false, new: [], removed: [], errors: [{ message: (e as Error).message }] };
    }
  }

  text(): string {
    const depth = new Map<number, number>();
    const lines: string[] = [];
    for (const n of this.nodes) {
      const d = n.parent == null ? 0 : (depth.get(n.parent) ?? 0) + 1;
      depth.set(n.id, d);
      const p = n.parent != null ? this.byId(n.parent) : undefined;
      const x = Math.round((n.m[4] - (p ? p.m[4] : 0)) * 100) / 100;
      const y = Math.round((n.m[5] - (p ? p.m[5] : 0)) * 100) / 100;
      lines.push(`${'  '.repeat(d)}${n.kind}${n.name ? ' ' + n.name : ''} x=${x} y=${y} w=${n.w} h=${n.h}`);
    }
    return lines.join('\n') + '\n';
  }

  node(id: number, sub?: string | null): NodeInfo | null {
    const n = this.nodes.find((x) => x.id === id && (x.sub ?? null) === (sub ?? null));
    if (!n) return null;
    const p = n.parent != null ? this.byId(n.parent) : undefined;
    const x = n.m[4] - (p ? p.m[4] : 0), y = n.m[5] - (p ? p.m[5] : 0);
    return {
      id, sub: sub ?? null, kind: n.kind, name: n.name, content: null,
      props: [['x', String(x)], ['y', String(y)], ['w', String(n.w)], ['h', String(n.h)]],
      box: { x, y, w: n.w, h: n.h },
      children: this.nodes.filter((c) => c.parent === id).map((c) => c.id),
    };
  }

  private conv = new WeakMap<RNode, RNode>();

  renderTree(page: number): RenderTree {
    const at = new Map<number, number>();
    this.nodes.forEach((n, i) => at.set(n.id, i));
    const end = this.nodes.map((_, i) => i + 1);
    for (let i = this.nodes.length - 1; i >= 0; i--) {
      const p = this.nodes[i].parent;
      if (p != null) {
        const pi = at.get(p);
        if (pi != null) end[pi] = Math.max(end[pi], end[i]);
      }
    }
    const nodes = this.nodes.map((n, i) => {
      const parent = n.parent == null ? null : at.get(n.parent) ?? null;
      const prev = this.conv.get(n);
      if (prev && prev.parent === parent && prev.end === end[i]) return prev;
      const c = { ...n, parent, end: end[i], pk: undefined };
      this.conv.set(n, c);
      return c;
    });
    return { page, bg: this.bg, frames: this.frames, nodes, fonts: [], diags: [] };
  }
}

export function fixtureCore(glyphs: Record<string, Record<string, string>>, trees: Record<string, RenderTree> = {}): CoreApi {
  return {
    open(text: string): CoreDoc {
      const t = trees[text] ?? (JSON.parse(text) as RenderTree);
      return new FixtureDoc(t);
    },
    glyphPath(font: string, gid: number): string {
      return glyphs[font]?.[gid] ?? '';
    },
  };
}
