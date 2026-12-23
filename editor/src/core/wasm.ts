import type { AstNode, Defect, Op, RenderTree } from '../state/types';

export interface PageInfo {
  id: number;
  name: string;
  frames: number[];
}

export interface CoreError {
  msg: string;
  line?: number;
  index?: number;
  op?: string;
}

export interface UndoState {
  can_undo: boolean;
  can_redo: boolean;
}

export interface ApplyResult {
  ok: boolean;
  changed: number[];
  created: number[];
  removed: number[];
  errors: CoreError[];
  undo: UndoState;
}

export interface StepResult extends UndoState {
  ok: boolean;
}

export interface ReplaceResult {
  ok: boolean;
  new: number[];
  removed: number[];
  errors: CoreError[];
}

export interface NodeInfo extends AstNode {
  id: number;
  sub: string | null;
  parent: number | null;
  path: string | null;
  page: number | null;
  children?: AstNode[];
  child_ids: number[];
  resolved: Record<string, string>;
  box: [number, number, number, number] | null;
  scene_path?: string;
  text_lines?: number;
  line?: number;
}

export interface PageNodeInfo {
  id: number;
  kind: 'page';
  name: string;
  props: [string, string][];
  child_ids: number[];
}

export interface CheckDefect extends Defect {
  node?: { id: number; sub: string | null };
  other?: string;
  px?: number;
  ratio?: number;
  needed?: number;
}

export interface CheckReport {
  screen: string;
  size: [number, number];
  ok: boolean;
  errors: number;
  warnings: number;
  defects: CheckDefect[];
  frame: number;
  origin: [number, number];
}

export interface ExportResult {
  files: { path: string; text: string }[];
  assets?: { path: string; bytes: Uint8Array }[];
  pending?: Promise<void>;
}

export interface PngResult {
  bytes: Uint8Array;
  w: number;
  h: number;
  scale: number;
}

export interface FontInfo {
  family: string;
  faces: string[];
}

export interface ImageInfo {
  src: string;
  w: number;
  h: number;
}

export class CoreFailure extends Error {
  errors: CoreError[];
  constructor(errors: CoreError[]) {
    super(errors.map((e) => (e.line ? `line ${e.line}: ${e.msg}` : e.msg)).join('; ') || 'core call failed');
    this.errors = errors;
  }
}

interface Exports {
  memory: WebAssembly.Memory;
  up_alloc(len: number): number;
  up_free(ptr: number, len: number): void;
  up_out_ptr(): number;
  up_out_len(): number;
  up_bin_ptr(): number;
  up_bin_len(): number;
  up_version(): number;
  up_font_add(ptr: number, len: number): number;
  up_image_add(sp: number, sl: number, ptr: number, len: number): number;
  up_asset(sp: number, sl: number, w: number, h: number, scale: number): number;
  up_library_add(np: number, nl: number, ptr: number, len: number): number;
  up_doc_open(ptr: number, len: number): number;
  up_doc_close(h: number): number;
  up_doc_apply(h: number, ptr: number, len: number): number;
  up_doc_undo(h: number): number;
  up_doc_redo(h: number): number;
  up_doc_replace(h: number, ptr: number, len: number): number;
  up_doc_text(h: number): number;
  up_doc_json(h: number): number;
  up_doc_library(h: number): number;
  up_doc_node(h: number, id: number, sp: number, sl: number): number;
  up_render_tree(h: number, page: number, mp: number, ml: number): number;
  up_glyph_path(fp: number, fl: number, gid: number): number;
  up_render_png(h: number, node: number, scale: number): number;
  up_check(h: number, node: number): number;
  up_export_code(h: number, screen: number, tp: number, tl: number): number;
  up_icons(qp: number, ql: number, limit: number): number;
  up_images(qp: number, ql: number): number;
  up_kit_list(): number;
  up_icons_add(ptr: number, len: number): number;
  up_icons_missing(): number;
}

const enc = new TextEncoder();
const dec = new TextDecoder();

class Raw {
  constructor(readonly x: Exports) {}

  put(data: string | Uint8Array): [number, number] {
    const bytes = typeof data === 'string' ? enc.encode(data) : data;
    const len = bytes.length;
    const ptr = this.x.up_alloc(len);
    new Uint8Array(this.x.memory.buffer, ptr, len).set(bytes);
    return [ptr, len];
  }

  with<T>(items: (string | Uint8Array)[], f: (args: number[]) => T): T {
    const held = items.map((i) => this.put(i));
    try {
      return f(held.flat());
    } finally {
      for (const [p, l] of held) this.x.up_free(p, l);
    }
  }

  text(): string {
    const p = this.x.up_out_ptr();
    const l = this.x.up_out_len();
    return l === 0 ? '' : dec.decode(new Uint8Array(this.x.memory.buffer, p, l));
  }

  json<T>(): T {
    return JSON.parse(this.text()) as T;
  }

  bin(): Uint8Array {
    const p = this.x.up_bin_ptr();
    const l = this.x.up_bin_len();
    return new Uint8Array(this.x.memory.buffer, p, l).slice();
  }
}

export class FontLoader {
  private readonly done = new Set<string>();
  private readonly busy = new Map<string, Promise<boolean>>();
  private readonly listeners = new Set<(files: string[]) => void>();

  constructor(
    private readonly base: string,
    private readonly add: (bytes: Uint8Array) => void,
  ) {}

  load(file: string): Promise<boolean> {
    if (this.done.has(file)) return Promise.resolve(false);
    const hit = this.busy.get(file);
    if (hit) return hit;
    const job = (async () => {
      try {
        const res = await fetch(this.base + encodeURIComponent(file));
        if (!res.ok) return false;
        this.add(new Uint8Array(await res.arrayBuffer()));
        return true;
      } catch {
        return false;
      } finally {
        this.done.add(file);
        this.busy.delete(file);
      }
    })();
    this.busy.set(file, job);
    return job;
  }

  async loadAll(files: string[]): Promise<number> {
    const got = await Promise.all(files.map((f) => this.load(f)));
    return got.filter(Boolean).length;
  }

  want(files: string[]): void {
    const fresh = files.filter((f) => !this.done.has(f) && !this.busy.has(f));
    if (!fresh.length) return;
    void Promise.all(fresh.map((f) => this.load(f))).then((got) => {
      const added = fresh.filter((_, i) => got[i]);
      if (added.length) for (const l of this.listeners) l(added);
    });
  }

  async idle(): Promise<void> {
    await Promise.all(this.busy.values());
  }

  onLoad(listener: (files: string[]) => void): () => void {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }
}

const rank = (path: string): number => [/^src\/screens\//, /^src\/components\//, /index\.html$/, /(?<!base|index)\.css$/].findIndex((r) => r.test(path)) >>> 0;

export class Doc {
  pages: PageInfo[];
  private closed = false;

  constructor(
    private readonly raw: Raw,
    readonly handle: number,
    pages: PageInfo[],
    private readonly fonts: FontLoader,
    private readonly wantPack: () => void,
    private readonly sizes: Map<string, { w: number; h: number }>,
    private readonly asset: (src: string) => Promise<Uint8Array | null>,
    private readonly loadIcons: () => Promise<number>,
  ) {
    this.pages = pages;
  }

  private get x(): Exports {
    if (this.closed) throw new Error('document is closed');
    return this.raw.x;
  }

  private track<T extends { pages?: PageInfo[] }>(r: T): T {
    if (r.pages) this.pages = r.pages;
    return r;
  }

  apply(ops: Op[] | Record<string, unknown>[], merge?: string): ApplyResult {
    const body = JSON.stringify(merge ? { ops, merge } : ops);
    this.raw.with([body], ([p, l]) => this.x.up_doc_apply(this.handle, p, l));
    return this.track(this.raw.json<ApplyResult & { pages?: PageInfo[] }>());
  }

  undo(): StepResult {
    this.x.up_doc_undo(this.handle);
    return this.track(this.raw.json<StepResult & { pages?: PageInfo[] }>());
  }

  redo(): StepResult {
    this.x.up_doc_redo(this.handle);
    return this.track(this.raw.json<StepResult & { pages?: PageInfo[] }>());
  }

  replace(text: string): ReplaceResult {
    this.raw.with([text], ([p, l]) => this.x.up_doc_replace(this.handle, p, l));
    return this.track(this.raw.json<ReplaceResult & { pages?: PageInfo[] }>());
  }

  text(): string {
    this.x.up_doc_text(this.handle);
    return this.raw.text();
  }

  json(): unknown {
    this.x.up_doc_json(this.handle);
    return this.raw.json<unknown>();
  }

  library(): unknown {
    this.x.up_doc_library(this.handle);
    return this.raw.json();
  }

  node(id: number, sub: string | null = null): NodeInfo | PageNodeInfo | null {
    const ok = this.raw.with([sub ?? ''], ([p, l]) => this.x.up_doc_node(this.handle, id, p, l));
    if (!ok) return null;
    const r = this.raw.json<Record<string, unknown>>();
    r.child_ids = (r.children as number[]) ?? [];
    delete r.children;
    delete r.ok;
    return r as unknown as NodeInfo | PageNodeInfo;
  }

  renderTreeText(page: number, mode: string | null = null): string {
    const ok = this.raw.with([mode ?? ''], ([p, l]) => this.x.up_render_tree(this.handle, page, p, l));
    if (!ok) throw new CoreFailure(this.raw.json<{ errors: CoreError[] }>().errors);
    return this.raw.text();
  }

  renderTree(page: number, mode: string | null = null): RenderTree {
    const tree = JSON.parse(this.renderTreeText(page, mode)) as RenderTree;
    if (tree.missing_fonts?.length) this.fonts.want(tree.missing_fonts);
    this.wantPack();
    for (const n of tree.nodes) {
      const srcs: string[] = [];
      if (n.image?.src.startsWith('art:')) srcs.push(n.image.src);
      for (const f of n.fills) if (f.t === 'image' && f.src.startsWith('art:')) srcs.push(f.src);
      for (const src of srcs) {
        const was = this.sizes.get(src);
        if (!was || was.w * was.h < n.w * n.h) this.sizes.set(src, { w: n.w, h: n.h });
      }
    }
    return tree;
  }

  async renderTreeReady(page: number, mode: string | null = null): Promise<RenderTree> {
    let tree = this.renderTree(page, mode);
    for (let round = 0; round < 3 && tree.missing_fonts?.length; round++) {
      const added = await this.fonts.loadAll(tree.missing_fonts);
      if (!added || this.closed) break;
      tree = this.renderTree(page, mode);
    }
    return tree;
  }

  async loadFonts(files: string[]): Promise<number> {
    return this.fonts.loadAll(files);
  }

  png(node: number, scale = 1): PngResult {
    const ok = this.x.up_render_png(this.handle, node, scale);
    this.wantPack();
    const meta = this.raw.json<{ w: number; h: number; scale: number; errors?: CoreError[] }>();
    if (!ok) throw new CoreFailure(meta.errors ?? []);
    return { bytes: this.raw.bin(), w: meta.w, h: meta.h, scale: meta.scale };
  }

  check(node: number): CheckReport {
    const ok = this.x.up_check(this.handle, node);
    const r = this.raw.json<CheckReport & { errors: unknown }>();
    if (!ok) throw new CoreFailure((r as unknown as { errors: CoreError[] }).errors);
    return r;
  }

  exportCode(node: number, target: string): ExportResult {
    const ok = this.raw.with([target], ([p, l]) => this.x.up_export_code(this.handle, node, p, l));
    if (!ok) return { files: [] };
    const r = this.raw.json<{ files: Record<string, string>; binary: Record<string, string>; need: { fonts: string[]; library: string[]; icons: boolean } }>();
    const { fonts, library } = r.need;
    const pending = fonts.length || library.length || r.need.icons ? Promise.all([this.fonts.loadAll(fonts), ...library.map((src) => this.asset(src)), ...(r.need.icons ? [this.loadIcons()] : [])]).then((got) => (got.some(Boolean) ? undefined : new Promise<void>(() => {}))) : undefined;
    return {
      pending,
      files: Object.entries(r.files)
        .map(([path, text]) => ({ path, text }))
        .sort((x, y) => rank(x.path) - rank(y.path) || x.path.localeCompare(y.path)),
      assets: Object.entries(r.binary).map(([path, b64]) => ({ path, bytes: Uint8Array.from(atob(b64), (c) => c.charCodeAt(0)) })),
    };
  }

  close(): void {
    if (!this.closed) this.raw.x.up_doc_close(this.handle);
    this.closed = true;
  }
}

export class Core {
  private readonly raw: Raw;
  private readonly glyphs = new Map<string, string>();
  private readonly assets = new Map<string, Promise<Uint8Array | null>>();
  private readonly artSizes = new Map<string, { w: number; h: number }>();
  readonly fonts: FontLoader;
  readonly packs: FontLoader;

  constructor(
    exports: Exports,
    fontBase = 'fonts/',
    private readonly libraryBase = 'library/',
    iconBase = 'icons/',
  ) {
    this.raw = new Raw(exports);
    this.fonts = new FontLoader(fontBase, (bytes) => this.addFont(bytes));
    this.packs = new FontLoader(iconBase, (bytes) => this.addIcons(bytes));
  }

  asset(src: string, scale = 2): Promise<Uint8Array | null> {
    if (!src.startsWith('art:') && !src.startsWith('lib:')) return Promise.resolve(null);
    const size = this.artSizes.get(src) ?? { w: 256, h: 256 };
    const key = src.startsWith('art:') ? `${src}@${size.w}x${size.h}@${scale}` : src;
    let job = this.assets.get(key);
    if (!job) {
      job = this.fetchAsset(src, size.w, size.h, scale);
      this.assets.set(key, job);
    }
    return job;
  }

  private async fetchAsset(src: string, w: number, h: number, scale: number): Promise<Uint8Array | null> {
    const ok = this.raw.with([src], ([p, l]) => this.raw.x.up_asset(p, l, w, h, scale));
    if (ok) return this.raw.bin();
    const r = this.raw.json<{ fetch?: string }>();
    if (!r.fetch) return null;
    try {
      const res = await fetch(this.libraryBase + encodeURIComponent(r.fetch));
      if (!res.ok) return null;
      const bytes = new Uint8Array(await res.arrayBuffer());
      const added = this.raw.with([src, bytes], ([np, nl, p, l]) => this.raw.x.up_library_add(np, nl, p, l));
      return added ? bytes : null;
    } catch {
      return null;
    }
  }

  get version(): { version: string; format: number } {
    this.raw.x.up_version();
    return this.raw.json();
  }

  open(text: string): Doc {
    const h = this.raw.with([text], ([p, l]) => this.raw.x.up_doc_open(p, l));
    const r = this.raw.json<{ ok: boolean; pages: PageInfo[]; errors: CoreError[] }>();
    if (!h) throw new CoreFailure(r.errors);
    return new Doc(this.raw, h, r.pages, this.fonts, () => this.wantIcons(), this.artSizes, (src) => this.asset(src), () => this.packs.loadAll(['phosphor.z']));
  }

  wantIcons(): void {
    if (this.raw.x.up_icons_missing()) this.packs.want(['phosphor.z']);
  }

  addIcons(bytes: Uint8Array): void {
    const ok = this.raw.with([bytes], ([p, l]) => this.raw.x.up_icons_add(p, l));
    if (!ok) throw new CoreFailure(this.raw.json<{ errors: CoreError[] }>().errors);
  }

  async ready(): Promise<void> {
    await Promise.all([this.fonts.idle(), this.packs.idle()]);
  }

  icons(query: string, limit = 200): { name: string; set: string; svg: string; tags: string[] }[] {
    this.raw.with([query], ([p, l]) => this.raw.x.up_icons(p, l, limit));
    const list = this.raw.json<{ name: string; set: string; svg: string; tags: string[] }[]>();
    this.wantIcons();
    return list;
  }

  images(query: string): { src: string; w: number; h: number; tags: string[]; alt: string }[] {
    this.raw.with([query], ([p, l]) => this.raw.x.up_images(p, l));
    return this.raw.json();
  }

  kitList(): { themes: { name: string; about: string }[]; components: string[] } {
    this.raw.x.up_kit_list();
    return this.raw.json();
  }

  glyphPath(font: string, gid: number): string {
    const key = `${font}#${gid}`;
    const hit = this.glyphs.get(key);
    if (hit !== undefined) return hit;
    this.raw.with([font], ([p, l]) => this.raw.x.up_glyph_path(p, l, gid));
    const d = this.raw.text();
    this.glyphs.set(key, d);
    return d;
  }

  addFont(bytes: Uint8Array): FontInfo {
    const ok = this.raw.with([bytes], ([p, l]) => this.raw.x.up_font_add(p, l));
    const r = this.raw.json<FontInfo & { errors?: CoreError[] }>();
    if (!ok) throw new CoreFailure(r.errors ?? []);
    return { family: r.family, faces: r.faces };
  }

  addImage(src: string, bytes: Uint8Array): ImageInfo {
    const ok = this.raw.with([src, bytes], ([sp, sl, p, l]) => this.raw.x.up_image_add(sp, sl, p, l));
    const r = this.raw.json<ImageInfo & { errors?: CoreError[] }>();
    if (!ok) throw new CoreFailure(r.errors ?? []);
    return { src: r.src, w: r.w, h: r.h };
  }
}

export async function loadCore(source: string | URL | BufferSource, opts: { fonts?: string; library?: string; icons?: string } = {}): Promise<Core> {
  let instance: WebAssembly.Instance;
  const near = (dir: string) => (typeof source === 'string' || source instanceof URL ? new URL(dir, new URL(String(source), globalThis.location?.href ?? 'http://localhost/')).href : dir);
  const fontBase = opts.fonts ?? near('fonts/');
  const libraryBase = opts.library ?? near('library/');
  const iconBase = opts.icons ?? near('icons/');
  if (typeof source === 'string' || source instanceof URL) {
    const res = await fetch(source);
    if (!res.ok) throw new Error(`cannot load the core from ${String(source)}: HTTP ${res.status}`);
    if (typeof WebAssembly.instantiateStreaming === 'function' && res.headers.get('content-type')?.includes('application/wasm')) {
      instance = (await WebAssembly.instantiateStreaming(res, {})).instance;
    } else {
      instance = (await WebAssembly.instantiate(await res.arrayBuffer(), {})).instance;
    }
  } else {
    instance = (await WebAssembly.instantiate(source, {})).instance;
  }
  return new Core(instance.exports as unknown as Exports, fontBase, libraryBase, iconBase);
}
