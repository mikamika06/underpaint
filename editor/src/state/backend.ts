import type { Op, RenderTree, Defect } from './types';

export interface PageInfo {
  id: number;
  name: string;
}

export interface ApplyResult {
  ok: boolean;
  changed: number[];
  errors: { message: string; op?: number; line?: number }[];
  inserted?: number[];
}

export interface UndoResult {
  ok: boolean;
  can_undo: boolean;
  can_redo: boolean;
}

export interface ReplaceResult {
  ok: boolean;
  new: number[];
  removed: number[];
  errors?: { message: string; line?: number }[];
}

export interface OpenResult {
  ok: boolean;
  pages: PageInfo[];
  errors: { message: string; line?: number }[];
}

export interface NodeInfo {
  id: number;
  sub: string | null;
  kind: string;
  name: string | null;
  content: string | null;
  props: [string, string][];
  resolved?: Record<string, unknown>;
  box?: { x: number; y: number; w: number; h: number };
  children?: number[];
  [k: string]: unknown;
}

export interface CheckReport {
  defects: Defect[];
  [k: string]: unknown;
}

export interface ExportResult {
  files: { path: string; text: string }[];
  assets?: { path: string; bytes: Uint8Array }[];
  pending?: Promise<void>;
}

export interface CoreDoc {
  readonly opened: OpenResult;
  apply(ops: Op[], merge?: string | null): ApplyResult;
  undo(): UndoResult;
  redo(): UndoResult;
  replace(text: string): ReplaceResult;
  text(): string;
  node(id: number, sub?: string | null): NodeInfo | null;
  renderTree(page: number, mode?: string | null): RenderTree;
  pages(): PageInfo[];
  png?(node: number, scale: number): Uint8Array;
  check?(node?: number | null): CheckReport;
  exportCode?(node: number, target: string): ExportResult;
  canUndo?(): boolean;
  canRedo?(): boolean;
  close?(): void;
  json?(): unknown;
  library?(): unknown;
}

export interface IconInfo {
  name: string;
  set: 'lucide' | 'ph' | string;
  svg?: string;
  tags?: string[];
}

export interface ImageInfo {
  src: string;
  w?: number;
  h?: number;
  tags?: string[];
}

export interface CoreApi {
  open(text: string): CoreDoc;
  glyphPath(font: string, gid: number): string;
  addFont?(bytes: Uint8Array): unknown;
  addImage?(src: string, bytes: Uint8Array): { w: number; h: number } | unknown;
  kitList?(): unknown;
  ready?(): Promise<void>;
  icons?(query: string): IconInfo[];
  images?(query: string): ImageInfo[];
}
