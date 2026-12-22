export type Hex = string;

export type Paint =
  | { t: 'solid'; c: Hex }
  | { t: 'linear'; angle: number; stops: [number, Hex][] }
  | { t: 'radial'; cx: number; cy: number; stops: [number, Hex][] }
  | { t: 'image'; src: string; fit: 'cover' | 'contain' | 'fill' };

export interface Stroke {
  paint: Paint;
  w: number;
  align: 'inside' | 'center' | 'outside';
  dash: number[];
  sides: string;
  cap?: 'butt' | 'round' | 'square';
  join?: 'miter' | 'round' | 'bevel';
}

export type Effect =
  | { t: 'drop' | 'inner'; x: number; y: number; blur: number; spread: number; c: Hex }
  | { t: 'blur' | 'bgblur'; r: number };

export interface ShapePath {
  d: string;
  fill: Paint | null;
  stroke: Paint | null;
  sw: number;
  dash?: number[];
  cap?: 'butt' | 'round' | 'square';
  join?: 'miter' | 'round' | 'bevel';
}

export interface GlyphRun {
  font: string;
  size: number;
  c: Hex;
  glyphs: [number, number, number][];
}

export interface RNode {
  id: number;
  sub: string | null;
  parent: number | null;
  end: number;
  pk?: string | null;
  path: string;
  kind: string;
  name: string | null;
  m: [number, number, number, number, number, number];
  w: number;
  h: number;
  bbox: [number, number, number, number];
  visible: boolean;
  locked?: boolean;
  opacity: number;
  blend: string;
  clip: boolean;
  radius: [number, number, number, number];
  fills: Paint[];
  strokes: Stroke[];
  effects: Effect[];
  shape: { paths: ShapePath[]; missing?: boolean } | null;
  text: { runs: GlyphRun[]; deco: { x: number; y: number; w: number; h: number; c: Hex }[] } | null;
  image: { src: string; fit: string; iw: number; ih: number; error?: string } | null;
  component: string | null;
  instance: { of: string; props: Record<string, string> } | null;
  layout: { dir: string; gap: number; pad: [number, number, number, number] } | null;
}

export interface RenderTree {
  page: number;
  bg: Hex;
  frames: number[];
  nodes: RNode[];
  fonts: string[];
  missing_fonts?: string[];
  diags: { frame: number; line: number; error: boolean; path: string; msg: string }[];
}

export type NodeRef = { id: number; sub?: string | null } | { path: string };

export type Op =
  | ({ op: 'set'; props: Record<string, string | null> } & NodeRef)
  | ({ op: 'text'; value: string } & NodeRef)
  | ({ op: 'rename'; name: string } & NodeRef)
  | ({ op: 'retype'; kind: string } & NodeRef)
  | { op: 'insert'; parent: number | string; index: number; node?: AstNode; source?: string }
  | ({ op: 'delete' } & NodeRef)
  | ({ op: 'move'; parent: number | string; index: number } & NodeRef)
  | { op: 'token'; name: string; value: string; mode?: string }
  | { op: 'style'; name: string; props: Record<string, string | null> }
  | { op: 'page.add'; name: string }
  | { op: 'page.rename'; id: number; name: string }
  | { op: 'page.delete'; id: number }
  | ({ op: 'component.create'; name: string } & NodeRef)
  | { op: 'replace'; find: string; with: string };

export interface AstNode {
  id?: number;
  kind: string;
  name?: string | null;
  content?: string | null;
  props: [string, string][];
  children?: AstNode[];
}

export interface Defect {
  id: string;
  check: string;
  severity: 'error' | 'warning';
  path: string;
  line: number;
  rect: [number, number, number, number];
  message: string;
  fix?: string;
}

export type Tool = 'move' | 'hand' | 'frame' | 'rect' | 'ellipse' | 'line' | 'text' | 'pen' | 'image';

export interface Viewport {
  x: number;
  y: number;
  zoom: number;
}

export interface Selection {
  id: number;
  sub: string | null;
}
