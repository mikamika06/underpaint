import type { CoreApi, CoreDoc, ApplyResult, UndoResult, ReplaceResult, OpenResult, NodeInfo, PageInfo, CheckReport, ExportResult, IconInfo, ImageInfo } from './backend';
import type { Op, RenderTree } from './types';
import { printNode, findAst } from './print';

type E = { msg?: string; message?: string; line?: number; index?: number };

interface RawDoc {
  pages: { id: number; name: string; frames?: number[] }[];
  apply(ops: Op[], merge?: string): { ok: boolean; changed: number[]; created?: number[]; removed?: number[]; errors: E[]; undo?: { can_undo: boolean; can_redo: boolean } };
  undo(): { ok: boolean; can_undo: boolean; can_redo: boolean };
  redo(): { ok: boolean; can_undo: boolean; can_redo: boolean };
  replace(text: string): { ok: boolean; new: number[]; removed: number[]; errors: E[] };
  text(): string;
  json(): unknown;
  library?(): unknown;
  node(id: number, sub?: string | null): Record<string, unknown> | null;
  renderTree(page: number, mode?: string | null): RenderTree;
  png(node: number, scale?: number): { bytes: Uint8Array };
  check(node: number): unknown;
  close(): void;
  exportCode?(node: number, target: string): ExportResult;
}

interface RawCore {
  open(text: string): RawDoc;
  glyphPath(font: string, gid: number): string;
  addFont(bytes: Uint8Array): unknown;
  addImage(src: string, bytes: Uint8Array): unknown;
  icons?(query: string): IconInfo[];
  images?(query: string): ImageInfo[];
  kitList?(): unknown;
  ready?(): Promise<void>;
}

const errs = (a: E[] | undefined) => (a ?? []).map((e) => ({ message: e.msg ?? e.message ?? 'error', line: e.line, op: e.index }));

class WasmDoc implements CoreDoc {
  opened: OpenResult;
  private u = false;
  private r = false;
  private exports = new Map<string, ExportResult>();
  private jsonCache: { v: number; j: unknown } | null = null;
  private libraryCache: { v: number; j: unknown } | null = null;
  private ver = 0;

  constructor(private d: RawDoc) {
    this.opened = { ok: true, pages: this.pages(), errors: [] };
  }

  pages(): PageInfo[] {
    return this.d.pages.map((p) => ({ id: p.id, name: p.name }));
  }

  canUndo(): boolean {
    return this.u;
  }

  canRedo(): boolean {
    return this.r;
  }

  apply(ops: Op[], merge?: string | null): ApplyResult {
    const r = this.d.apply(ops, merge ?? undefined);
    this.ver++;
    if (r.undo) {
      this.u = r.undo.can_undo;
      this.r = r.undo.can_redo;
    }
    return { ok: r.ok, changed: r.changed ?? [], errors: errs(r.errors), inserted: r.created ?? [] };
  }

  undo(): UndoResult {
    const r = this.d.undo();
    this.ver++;
    this.u = r.can_undo;
    this.r = r.can_redo;
    return r;
  }

  redo(): UndoResult {
    const r = this.d.redo();
    this.ver++;
    this.u = r.can_undo;
    this.r = r.can_redo;
    return r;
  }

  replace(text: string): ReplaceResult {
    const r = this.d.replace(text);
    this.ver++;
    if (r.ok) this.u = true;
    return { ok: r.ok, new: r.new ?? [], removed: r.removed ?? [], errors: errs(r.errors) };
  }

  text(): string {
    return this.d.text();
  }

  node(id: number, sub?: string | null): NodeInfo | null {
    let n: Record<string, unknown> | null;
    try {
      n = this.d.node(id, sub ?? null);
    } catch {
      return null;
    }
    if (!n) return null;
    const b = n.box as number[] | null | undefined;
    const self = this;
    const out = {
      ...n,
      id,
      sub: (n.sub as string | null) ?? null,
      kind: String(n.kind),
      name: (n.name as string | null) ?? null,
      content: (n.content as string | null) ?? null,
      props: (n.props as [string, string][]) ?? [],
      box: Array.isArray(b) ? { x: b[0], y: b[1], w: b[2], h: b[3] } : undefined,
      children: (n.child_ids as number[]) ?? (Array.isArray(n.children) && typeof n.children[0] === 'number' ? (n.children as number[]) : []),
    } as NodeInfo;
    Object.defineProperty(out, 'source', { get: () => (sub ? undefined : self.source(id)), enumerable: false });
    return out;
  }

  json(): unknown {
    if (!this.jsonCache || this.jsonCache.v !== this.ver) this.jsonCache = { v: this.ver, j: this.d.json() };
    return this.jsonCache.j;
  }

  library(): unknown {
    if (!this.libraryCache || this.libraryCache.v !== this.ver) this.libraryCache = { v: this.ver, j: this.d.library?.() ?? null };
    return this.libraryCache.j;
  }

  source(id: number): string | undefined {
    const a = findAst(this.json(), id);
    return a ? printNode(a).replace(/\n$/, '') : undefined;
  }

  renderTree(page: number, mode?: string | null): RenderTree {
    return this.d.renderTree(page, mode ?? null);
  }

  png(node: number, scale: number): Uint8Array {
    return this.d.png(node, scale).bytes;
  }

  check(node?: number | null): CheckReport {
    if (!node) return this.checkAll();
    const r = this.d.check(node) as CheckReport;
    return { ...r, defects: r.defects ?? [] };
  }

  private checkAll(): CheckReport {
    const reports = this.d.pages.flatMap((p) => p.frames ?? []).map((f) => ({ f, r: this.d.check(f) as CheckReport }));
    const defects = reports.flatMap(({ f, r }) => (r.defects ?? []).map((x) => ({ ...x, id: `${f}:${x.id}` })));
    const errors = defects.filter((x) => x.severity === 'error').length;
    return { defects, errors, warnings: defects.length - errors, ok: errors === 0 };
  }

  exportCode(node: number, target: string): ExportResult {
    if (!this.d.exportCode) return { files: [] };
    const key = `${this.ver}:${node}:${target}`;
    let hit = this.exports.get(key);
    if (!hit) {
      hit = this.d.exportCode(node, target);
      if (this.exports.size > 24) this.exports.clear();
      if (!hit.pending) this.exports.set(key, hit);
    }
    return hit;
  }

  close(): void {
    this.d.close();
  }
}

export function adaptCore(core: RawCore): CoreApi {
  return {
    open(text: string): CoreDoc {
      return new WasmDoc(core.open(text));
    },
    glyphPath(font: string, gid: number): string {
      return core.glyphPath(font, gid);
    },
    addFont(bytes: Uint8Array) {
      return core.addFont(bytes);
    },
    addImage(src: string, bytes: Uint8Array) {
      return core.addImage(src, bytes);
    },
    icons(query: string) {
      return core.icons?.(query) ?? [];
    },
    images(query: string) {
      return core.images?.(query) ?? [];
    },
    kitList() {
      return core.kitList?.();
    },
    ready() {
      return core.ready?.() ?? Promise.resolve();
    },
  };
}
