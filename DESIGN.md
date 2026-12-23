# Underpaint design notes

Underpaint is a small design canvas built for AI coding agents. An agent writes screens in a text format
(`docs/FORMAT.md`), sees them rendered, gets a numbered list of what is wrong, and a human opens the same file in
a Figma-style editor, edits it, and exports working code. One Rust core does parsing, layout, text, rendering,
checks and code export; it runs natively in the CLI and the MCP server and as WebAssembly in the editor.

## 1. Repository layout

```
crates/core      underpaint-core: document, layout, text, render, checks, export, import
crates/cli       underpaint binary: CLI, MCP server, live server, native window
crates/wasm      underpaint-wasm: the core for the editor (C ABI, JSON in and out)
editor/          the editor (TypeScript, Preact, esbuild); dist/ is embedded in the binary
kit/             the built-in design kit (.up files) and its previews
assets/          fonts, icon sets, image library (each with its licence)
docs/            FORMAT.md (the format contract), guide topics printed by `underpaint guide`
gallery/         the proof gallery: prompts, transcripts, documents, renders, exports
oracle/          browser comparisons: layout boxes, pixel diffs of exported code, editor frame rate
tests/           corpora with planted defects, round-trip fixtures
tools/           build and evaluation scripts
```

## 2. Pipeline

```
text (.up) ──parse──> Doc (AST v2) ──resolve──> resolved tree (El) ──layout──> Scene
                        ▲   │                                                  │
                 ops ───┘   └──print──> text                 render tree (JSON, editor)
                                                             PNG / SVG (tiny-skia)
                                                             checks (Report)
                                                             export (HTML/CSS, React+Tailwind, SwiftUI)
```

- **Doc** is the document as written: a tree of generic nodes (`kind`, `name`, `content`, ordered `props`,
  `children`, `comments`) plus `uses`, `tokens` (with modes), `styles`, `components` (with `when` blocks) and
  `pages`. It is the single source of truth for the CLI, the MCP server and the editor. Printing it gives the
  canonical text (`docs/FORMAT.md` section 12).
- **resolve** expands `use`, styles, components and variants, substitutes tokens for the active mode, and
  converts props to typed fields (`El`). Unknown props, tokens, icons and components become `syntax` defects
  with the source line, never a crash.
- **layout** runs taffy (flexbox and grid) with Figma sizing semantics (fill, hug, fixed), places free-frame
  children by constraints, and shapes text with rustybuzz.
- Everything after layout reads the same `Scene`, so the editor, the PNG, the checks and the exported code agree
  on every box.

## 3. Document identity and editing

- Every AST node carries an `id: u32`, unique within a Doc and assigned when parsed or inserted. Ids are not
  printed. Pages carry ids too.
- **Paths** are the agent-facing address: `Screen/layer/layer` by names (version 1). A node without a name is
  addressed by its kind (`Home/list/text`); when several siblings share a segment, each gets `[k]`, counted
  from 1 among the siblings with that same segment (`Home/list/row[2]`, `Home/list/item[1]`). `row#2` is
  accepted as another spelling of `row[2]`. These are exactly the paths in check reports and in the render
  tree. A path that continues past a component instance (`Home/form/email/label`) addresses that instance with
  `sub = "label"`.
- **Ops** (JSON) change a Doc. Each op addresses a node by `id` or by `path`:

```json
{"op":"set","id":12,"props":{"fill":"#FF5A5F","w":"fill"}}       // null removes a prop
{"op":"text","id":12,"value":"New label"}
{"op":"rename","id":12,"name":"title"}
{"op":"retype","id":12,"kind":"row"}
{"op":"insert","parent":7,"index":2,"node":{"kind":"text","content":"Hi","props":[["size","15"]]}}
{"op":"insert","parent":7,"index":-1,"source":"row actions gap=12\n  Button \"Pay\""}
{"op":"delete","id":12}
{"op":"move","id":12,"parent":7,"index":0}
{"op":"token","name":"accent","value":"#5B5BD6","mode":"dark"}
{"op":"style","name":"card","props":{"radius":"24"}}
{"op":"page.add","name":"Desktop"} {"op":"page.rename","id":2,"name":"Web"} {"op":"page.delete","id":2}
{"op":"component.create","id":12,"name":"PlanCard"}      // turns a node into a component, leaves an instance
{"op":"replace","find":"#2563EB","with":"$accent"}       // text-level replace, version 1
```

- **Op semantics.** A batch is atomic: the first failing op rejects the whole batch, the document is unchanged
  and the result carries `{"index", "op", "msg"}` for it. The `patch` command and MCP tool go on past a failing op so
  that one reply names every failing op (`3 of 26 edits failed; …`, later ops see the document without the failed
  ones); the file is still unchanged. A `replace` whose `find` spans lines matches ignoring the column spacing and,
  failing that, ignoring a uniform shift of indentation (the `with` lines move by the same shift). In the 23.12 bench
  two of one agent's five failed patches were blocks copied at the wrong indentation; replayed with this, the second
  batch applies and the three retries after it are not needed. Success returns `changed` (ids whose own props or
  children changed), `created` (new nodes and pages) and `removed` (every id that left the document).
  `index` is the final position among the parent's children (`-1` or past the end appends; for `move` it is
  counted after the node left its old place). `parent` may be a node id, a page id or name (a top-level
  frame), or a path. `set` values are strings, numbers (printed with at most 2 decimals), booleans or `null`
  (removes the prop); the key `content` sets the quoted text; on a page id `set` edits page props. With
  `sub`, `set` and `text` write overrides on the instance (`sub` `body/title` gives `body.title.color=...`).
  New props are appended in the key order of the JSON object (alphabetical, serde_json default).
  `delete` on a page id is `page.delete`; the last page cannot be deleted. The version 1 names `unset`
  (`props: [keys]`), `remove` and `add` still work.
- **`retype`** (`id` or `path`, `kind`) changes a node's kind and keeps its id, name, comments and children.
  Props that no longer apply are dropped (`dir` and `layout` for a kind that sets its own direction, `wrap`
  outside row and col, `cols` and `rows` outside grid, box layout props on a leaf, text props when text stops
  being text); quoted content is kept only within the same family. Instances, pages, layers inside an instance
  and leaf kinds with children are rejected.
- **`component.create`** (`id` or `path`, `name`, optional `params: {"name": "default"}`) moves the node into a
  new component `name` (appended to `components`) and leaves an instance in its place. The instance keeps the
  node's id, name and comments and the placement props `x y left top right bottom pos`; everything else stays
  on the component root (a `screen` root becomes `frame`). The component's layers get fresh ids: the result
  lists the instance in `changed`, the component's nodes in `created` and the node's old descendants in
  `removed`. The page draws exactly as before. A top-level instance without `w` takes its width for
  auto-placement from the component root. Errors: a page, a layer inside an instance (`sub`), a name that
  does not start with a capital letter, or a name already in use.
- **Undo and redo** are snapshot based: before each op batch the core keeps a copy of the Doc (ids included);
  batches with the same `merge` key in a row (one drag) make one step. 200 steps are kept. An external change
  (the agent rewrote the file) is one more step, so a human can undo an agent's edit. Ids are never reused:
  the session keeps a high-water mark, so an id freed by undo is not handed to a later node.
- **Reload with stable ids.** `Doc::replace_from(text)` parses the new text and gives each new node the id of
  the old node with the same path and kind, so the editor keeps its selection and knows which nodes are new
  (it animates them in). A second pass matches what is left by parent, kind and name in sibling order, so a
  node keeps its id when an unnamed sibling is added before it (`text` becoming `text[1]`). Pages match by
  name, then by position. Component layers match inside their component.

## 4. Render tree (core to editor)

`render_tree(page_id, mode)` returns everything the editor needs to draw a page and hit-test it, with all
values resolved:

```json
{
  "page": 1, "bg": "#E9E9ECFF",
  "frames": [3, 40],
  "nodes": [
    {
      "id": 3, "sub": null, "parent": null, "end": 24, "path": "Home", "kind": "screen", "name": "Home",
      "m": [1,0,0,1,0,0], "w": 393, "h": 852,
      "bbox": [0,0,393,852],
      "visible": true, "opacity": 1, "blend": "normal", "clip": true,
      "radius": [0,0,0,0],
      "fills": [{"t":"solid","c":"#FFFFFFFF"}],
      "strokes": [{"paint":{"t":"solid","c":"#E4E4E7FF"},"w":1,"align":"inside","dash":[],"sides":"all"}],
      "effects": [{"t":"drop","x":0,"y":4,"blur":12,"spread":0,"c":"#0000001A"}],
      "shape": null, "text": null, "image": null,
      "component": null, "instance": null, "layout": {"dir":"col","gap":16,"pad":[24,24,24,24]}
    }
  ],
  "fonts": ["inter@wght=600,opsz=20"],
  "missing_fonts": [],
  "diags": [{"frame": 3, "line": 12, "error": true, "path": "Home/list/x", "msg": "unknown property `foo`"}]
}
```

- `parent` is the index of the parent in `nodes` (not an id: layers inside an instance share the instance's
  id); `end` is the index just past the node's last descendant, so `nodes[i+1..end]` is its subtree. `bbox` is
  `[x, y, w, h]` in page coordinates. Every colour, `bg` included, is `#RRGGBBAA`. `diags` are the syntax
  problems found while resolving the page (unknown props, tokens, icons, components).
- `layout.dir` is `row`, `col`, `stack`, `grid` or `none`; a `free` frame (or `layout=none`) reports `none`, so
  the editor knows its children are placed by `x`, `y` (and pinned by `ch`, `cv`).
- Top-level frames are placed at their `x`, `y` (or auto-placed, `docs/FORMAT.md` section 1) and always have
  `clip: true`. `radius` is already clamped to half the shorter side. Opacity is the node's own; the canvas
  composes it as a group (the PNG renderer draws a node with opacity below 1 into a layer).
- A node's strokes are painted after its descendants (on top of them), as the PNG renderer does; fills,
  shadows, image, text and shape are painted before the descendants.
- `image.error` is set when the bytes were not available (`up_image_add` them in the editor); `iw`, `ih` are
  then 0. An unknown icon gives its box outline as the shape with `"missing": true`.
- `instance.props` holds only the declared parameters the instance sets (its quoted text counts as the first
  parameter).

- `m` is the absolute affine transform `[a,b,c,d,e,f]` from the node's local box `(0..w, 0..h)` to page
  coordinates; `bbox` is the axis-aligned bounds of the transformed box. `rotate=` turns a node about its centre
  and its subtree turns with it: `m` is the parent's transform times that rotation, the same transform the PNG
  renderer uses (`render::node_transforms`).
- `kind` is the node kind, with the shape named: `ellipse`, `line`, `polygon`, `star`, `path`, and `chart` for
  every chart kind. A shape node keeps its paint on the node (`fills`, and `strokes` with `cap` and `join`) and
  its geometry in `shape.paths` (whose `fill` and `stroke` are then null); a `line` has no fills and a centred
  stroke. Chart and icon nodes have empty `fills` and `strokes`: each path carries its own `fill`, `stroke`,
  `sw`, `cap`, `join` and `dash`, with the part's opacity already in the colours.
- `fills` lists every paint (first on top), `strokes` carries `align` (`inside`, `center`, `outside`), `dash`
  and `sides` (`all` or a comma list such as `top,bottom`); `blend` is the CSS blend mode name.
- `missing_fonts` lists the font files the tree asked for that this build has not loaded (the browser build
  embeds Inter only). The tree is drawn with the fallback meanwhile; `wasm.ts` fetches `fonts/<file>`, adds it
  with `up_font_add` and tells the editor to render again (`Core.fonts.onLoad`).
- Nodes come in paint order (pre-order). A node with `clip: true` clips the nodes below it in the tree to its
  rounded box.
- Paints: `{"t":"solid","c":"#RRGGBBAA"}`, `{"t":"linear","angle":180,"stops":[[0,"#..."],[1,"#..."]]}`,
  `{"t":"radial","cx":0.3,"cy":0.2,"stops":[...]}`, `{"t":"image","src":"lib:portrait-03","fit":"cover"}`.
- Effects: `drop`, `inner` (x, y, blur, spread, c), `blur` (r), `bgblur` (r).
- `shape`: `{"paths":[{"d":"M...","fill":paint|null,"stroke":{...}|null,"sw":2,"cap":"round","join":"round"}]}`
  in local coordinates, for ellipses, polygons, stars, paths, icons and charts.
- `text`: `{"runs":[{"font":"inter@wght=600,opsz=20","size":15,"c":"#...","glyphs":[[gid,x,y],...]}],
  "deco":[{"x":0,"y":18,"w":80,"h":1,"c":"#..."}]}` with baseline glyph origins in local coordinates.
  `glyph_path(font, gid)` returns the outline as an SVG path for a 1 px em, y down; the editor caches one
  `Path2D` per glyph and scales it.
- `image`: `{"src":"...","fit":"cover","iw":800,"ih":800}`; the editor loads the bytes from the server
  (`/api/asset?src=`) or from the core (`lib:` and `art:` sources, `Core.asset(src)`): `art:` is drawn by the
  core at the node's size at 2x, and a `lib:` photo the build does not embed is fetched from `library/<name>.jpg`
  next to the editor and registered with `up_library_add`. Until then `image.error` says `not loaded`.
- Layers inside a component instance have `id` = the instance's id and `sub` = their layer path inside it
  (`"label"`, `"body/title"`). Editing such a layer writes an override on the instance (`label.color=...`).
- `component` is set on component tiles; `instance` = `{"of":"Button","props":{"variant":"ghost"}}`.

## 5. WebAssembly interface

`crates/wasm` exports a C ABI. Strings go in as UTF-8 bytes in memory from `up_alloc`; results come back as JSON
in a buffer read with `up_out_ptr` and `up_out_len` (binary results with `up_bin_ptr`, `up_bin_len`). One
document handle per open file.

| export | in | out |
|---|---|---|
| `up_font_add(bytes)` | a TTF/OTF file | `{"family":..., "faces":[...]}` |
| `up_image_add(src, bytes)` | image bytes for a `src` | `{"w":..,"h":..}` |
| `up_asset(src, w, h, scale)` | an `art:` or `lib:` source | PNG (art at `w`x`h` times `scale`) or the embedded JPEG in the binary buffer; for a library photo this build does not embed, `ok: false` and `"fetch": "<name>.jpg"` |
| `up_library_add(src, bytes)` | a library photo fetched at run time | `{"w":..,"h":..}`; `lib:` sources then resolve everywhere (tree, PNG, checks) |
| `up_doc_open(text) -> handle` | `.up` or JSON text | `{"ok":true,"pages":[{"id":1,"name":".."}],"errors":[...]}` |
| `up_doc_apply(h, ops_json)` | ops, optional `merge` | `{"ok":true,"changed":[ids],"errors":[]}` |
| `up_doc_undo(h)`, `up_doc_redo(h)` | | `{"ok":true,"can_undo":..,"can_redo":..}` |
| `up_doc_replace(h, text)` | external change | `{"ok":true,"new":[ids],"removed":[ids]}` |
| `up_doc_text(h)` | | canonical text |
| `up_doc_library(h)` | | the kit's share of the document: tokens, styles, components (section 6) |
| `up_doc_node(h, id, sub)` | | the AST node with its props, resolved values and computed box |
| `up_render_tree(h, page, mode)` | | render tree JSON (section 4) |
| `up_glyph_path(font, gid)` | | SVG path string |
| `up_render_png(h, node, scale)` | | PNG bytes (thumbnails, export) |
| `up_check(h, node)` | | the check report JSON |
| `up_export(h, node, target)` | `html`, `react`, `swiftui`, `css`, `tailwind` | `{"files":[{"path":..,"text":..}]}` |
| `up_kit_list()` | | `{"themes":[{"name","about"}],"components":[signature]}` |
| `up_icons(query, limit)` | empty, `lucide:` or `ph:` lists a set; other text searches by meaning | `[{"name","set","svg","tags"}]`, at most `limit` (0 means 200) |
| `up_images(query)` | | `[{"src":"lib:..","w","h","tags","alt"}]`, the whole library for an empty query |
| `up_icons_add(bytes)` | the Phosphor pack `icons/phosphor.z` | `{"count":..}` |
| `up_icons_missing()` | | returns 1 when something asked for a Phosphor icon and the pack is not loaded |
| `up_import_figma(json)` | Figma REST file JSON | `{"text": "..."}` |


Calling convention (M1, `crates/wasm/src/lib.rs`): a string or byte argument is a `(ptr, len)` pair the caller
allocated with `up_alloc` and frees with `up_free(ptr, len)` after the call. Every call returns an `i32` (1 ok,
0 failed) except `up_doc_open`, which returns the handle (0 on failure). The JSON result of the last call is at
`up_out_ptr`/`up_out_len`; read (copy) it before the next call. Failures are JSON too:
`{"ok": false, "errors": [{"msg": ..., "line"?: ..., "index"?: ..., "op"?: ...}]}`.

- `up_doc_open(ptr, len)`: `.up` text or JSON (version 1 `{"screens": ...}` or the Doc JSON form). Returns
  `{"ok", "handle", "pages": [{"id","name","frames":[ids]}], "errors"}`. A text with errors does not open;
  `errors` then lists every parse error of the text at once (`{"line","msg"}`, sorted by line).
- `up_doc_apply(h, ptr, len)`: a JSON array of ops, or `{"ops": [...], "merge": "drag-12"}`. Returns
  `{"ok", "changed", "created", "removed", "errors", "pages", "undo": {"can_undo","can_redo"}}`.
- `up_doc_undo(h)`, `up_doc_redo(h)`: `{"ok", "can_undo", "can_redo", "pages"}`; `ok` is false when there was
  nothing to undo.
- `up_doc_replace(h, ptr, len)`: `{"ok", "new", "removed", "errors", "pages", "undo"}`; on parse errors the
  document is unchanged and `errors` lists all of them.
- `up_doc_text(h)`: the canonical text (raw UTF-8, not JSON). `up_doc_json(h)`: the Doc JSON form
  (`ast::doc_to_json`, lossless: ids, comments and lines included). `up_doc_close(h)` frees a handle.
- `up_doc_node(h, id, sub_ptr, sub_len)`: the AST node (`id, kind, name, content, props, line, comments`),
  `children` (ids), `parent`, `path`, `page`, `resolved` (props after token substitution), `box`
  (`[x, y, w, h]` on the page, or null for component layers) and `scene_path`. For a page id: `kind: "page"`,
  `name`, `props`, `children`.
- `up_render_tree(h, page, mode_ptr, mode_len)`: section 4; an empty mode is the default (first) mode; page 0
  means the first page. The output is the JSON text itself.
- `up_glyph_path(font_ptr, font_len, gid)`: the SVG path text (empty when the glyph has no outline).
- `up_render_png(h, node, scale)`: renders the top-level frame that holds `node` (a page id renders its first
  frame); for a node inside a frame the PNG is cropped to the node's box. JSON `{"w","h","scale","bytes"}` and
  the PNG in `up_bin_ptr`/`up_bin_len`.
- `up_check(h, node)`: the version 1 report for the frame that holds `node`, with `rect`s moved to page
  coordinates, `origin` (the frame's page position), `frame` (its id) and `node: {"id","sub"}` on every defect.
- `up_font_add(ptr, len)`: reads the family and its axes or style; the bytes are kept for the text engine
  (milestone 1 shapes with the bundled Inter only). `up_image_add(src_ptr, src_len, ptr, len)` decodes the
  image once to validate it and keeps the bytes for `src`; layout decodes it once more and caches the result by
  content hash. `up_version()`: `{"version", "format": 2, "embed_fonts", "embed_library"}`.

Built-in `use` lines in the browser: the session keeps the author's Doc exactly as parsed, and every call that
draws or measures (`up_render_tree`, `up_render_png`, `up_check`, `up_doc_node`) works on a throwaway copy with
the kit merged in (`underpaint_core::expand_kit`, the same merge `Engine::parse_with_all` does). `up_doc_text`,
`up_doc_json`, ops, undo and export read the author's Doc, so the kit is never written into the file. An unknown
kit theme fails `up_doc_open` and `up_doc_replace` as it fails the CLI. File `use` lines are not read in the
browser.

TypeScript: `editor/src/core/wasm.ts` wraps all of this (`loadCore(url | bytes, {fonts, library})`, `Core`,
`Doc`). Build: `tools/build-wasm.sh`, which is `cargo build --release --target wasm32-unknown-unknown -p
underpaint-wasm` followed by `wasm-opt -Oz` in place (binaryen; `WASM_OPT` names the binary; without it the
script warns and leaves the unoptimised module). CI, Pages and Release install binaryen 134 before they build. The wasm crate depends on the core with `default-features = false`, so only Inter and the
Lucide icons are embedded; other fonts, the library photos and the Phosphor pack load at run time. `wasm.ts`
asks `up_icons_missing` after a render tree, PNG or icon list, fetches `icons/phosphor.z` next to the editor,
passes it to `up_icons_add` and tells the editor to render again (`Core.packs.onLoad`); `Core.ready()` waits
for the fonts and packs on the way. Until the pack arrives a `ph:` icon draws as missing, without a substitute
or a diagnostic. `editor/build.mjs` copies exactly one
file, `$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/underpaint_wasm.wasm` (or `UP_WASM`), asks it
`up_version()` and stops with an error when the file is missing or was built with fonts, photos or the Phosphor pack embedded (a
workspace build with the CLI turns the core's default features on); it also copies `assets/fonts` to
`dist/fonts`, `assets/library` to `dist/library` and the Phosphor pack to `dist/icons`. Proof and timings:
`node tools/wasm-smoke/run.mjs [--wasm path] [--browser chromium] [--out dir]` (needs `npm install` in
`editor/` and `oracle/`).

## 6. Editor

TypeScript with Preact and signals, bundled by esbuild into `editor/dist` (no runtime CDN).

- **Store** (`editor/src/state`) holds the open documents, current page, selection (ids plus `sub`), hover,
  tool, viewport (`x`, `y`, `zoom`), the latest render tree, and the undo state. All changes go through
  `store.apply(ops, {merge})`, which calls the core, refreshes the render tree and notifies subscribers.
- **Canvas** (`editor/src/canvas`) draws the render tree with Canvas 2D: rounded rects, paths, gradients,
  image fills, shadows (offscreen layers), blurs (`filter`), blend modes (`globalCompositeOperation`), glyphs as
  cached `Path2D`. While zooming and panning it draws cached bitmaps of each top-level frame and re-renders
  them sharp when the view rests, so frame time does not depend on document size.
- **Interaction**: hover outline, click and marquee selection, deep select (double click, Cmd/Ctrl click),
  move (in auto layout: reorder with an insertion line; in free frames: x/y with smart guides and spacing
  readouts), resize handles (switch the side to fixed), rotate, text editing in place, creation tools
  (frame F, rect R, ellipse O, line L, text T, pen P, image), keyboard (arrows, Shift+arrows, Delete, Cmd+D,
  Cmd+G frame selection, Shift+A add auto layout, Cmd+Alt+K create component, Cmd+Z / Shift+Cmd+Z, Shift+1 fit,
  Shift+2 zoom to selection, Cmd+0 100 %), space-drag and trackpad pan, pinch and Ctrl+wheel zoom.
- **Panels** (`editor/src/panels`): pages and layers (tree, rename, hide, lock, drag to reorder), assets
  (components with their variant grid, icons, image library, styles and tokens with modes), design properties
  (frame size and device presets, auto layout, grid, constraints, layer, fill, stroke, effects, text with the
  font picker, instance properties and variants), code (HTML, React+Tailwind, SwiftUI for the selection),
  checks (the defect list; clicking one zooms to it and draws the overlay), export.
- **Live sync**: in the served editor an `EventSource` on `/api/events` receives external file changes; the
  editor calls `up_doc_replace` and animates new nodes in, so an agent's work appears as it is written.
  Saves are debounced `PUT /api/file` calls with the canonical text.

**Kit in the panels.** `up_doc_library(h)` returns what the built-in kit adds to the author's Doc: the modes of
the merged Doc and the tokens (in the order of `kit/kit.up`), type styles and components the document does not
define itself. `up_doc_json` stays the author's Doc. The panels read both (`panels/model.ts`), mark every kit
item and keep it read-only: no swatch editor or number field for a kit token, and inserting a kit component
writes one instance line. The Design panel resolves `$token` values in the mode of the selected screen
(`mode=`), else the mode of the top bar; "Colours on this page" names each drawn colour after the token that
gives it in that screen's mode, preferring tokens the document refers to. Asset previews are redrawn only when
tokens, styles, components, `use` lines or the mode change.

### 6.1 Editor canvas internals (editor-canvas)

- **Store** (`editor/src/state/store.ts`) is one `Store` instance with Preact signals: `docs`, `activeKey`,
  `page`, `mode`, `tree`, `version` (bumped on every document change), `selection` (`{id, sub}` list), `hover`,
  `tool`, `viewport` (`x`, `y` = page point at the canvas top-left, `zoom`), `canvasSize`, `canUndo`, `canRedo`,
  `editingText`, `defects`, `activeDefect`, `live`, `actions` (the command registry for menus and Cmd+K), `files`,
  `demos`, `interacting`. Computed: `active`, `pages`, `index` (key `id` or `id:sub` to node), `children`,
  `selectedNodes`, `selectionBounds`, `dirty`. All edits go through `apply(ops, {merge, select})`; `undo()`,
  `redo()`, `replace(text, by)`; events with `on(name, fn)`: `applied`, `undo`, `redo`, `replaced`, `tree`,
  `opened`, `saved`, `error`, `zoom-to`, `edit-text`. The store talks to the core only through `CoreDoc`
  (`state/backend.ts`); `state/coreadapter.ts` adapts the wasm wrapper, `state/fixture.ts` serves render-tree
  fixtures for tests.
- **Render tree parent.** The core emits `parent` as the index of the parent node in `nodes` and `end` as the
  index after the subtree. `state/tree.ts` normalizes once per tree: `parent` becomes the parent's id and `pk` the
  parent's key (`id` or `id:sub`), so instance layers resolve to the right parent.
- **Renderer** (`canvas/renderer.ts`) draws nodes in paint order: drop shadows (canvas shadows drawn from an
  off-canvas copy, offset and blur scaled by the transform), background blur (blurred copy of what is behind,
  clipped to the shape), fills last to first, image, inner shadows, shape paths, glyph runs (one cached `Path2D`
  per run built from per-glyph paths), children (clipped to the rounded box when `clip`), then strokes on top (as
  the core does). Group opacity, blend modes and layer blur use an offscreen layer; a leaf with one fill uses
  `globalAlpha`. Blur radius `r` is drawn as a Gaussian with sigma `r / 2`, the same as shadows.
- **Frame bitmaps** (`canvas/frames.ts`, `canvas/view.ts`). Each top-level frame is cached as a bitmap at the
  device scale `zoom * dpr`, keyed by a signature of its subtree. While the view moves the cached bitmaps are
  scaled; when it rests for 140 ms the viewport snaps to whole device pixels and the visible frames re-render
  sharp, nearest first, 10 ms per animation frame. A frame whose bitmap would exceed 4096 x 4096 px is drawn
  directly with culling. Frames outside the view are skipped; the cache keeps at most 96 M px (LRU).
- **Overlay** is a second canvas above the content: frame titles, hover, selection with handles and the size
  pill, smart guides and red spacing readouts, the auto-layout insertion line, marquee, creation previews, the
  defect rectangle. Redrawing it never touches the content canvas.
- **Hit testing** (`canvas/hit.ts`) walks nodes in reverse paint order through the inverse transforms and the
  clip chain. A click picks the child of a top-level frame (or the sibling level of the current selection);
  Cmd/Ctrl-click picks the deepest node, double-click goes one level deeper and edits text.
- **Gestures** are one undo step each: every drag applies its ops with one `merge` key. Moving in auto layout
  applies `move` ops (index among the new parent's children without the dragged node) as the insertion point
  changes, so the core reflows live while a ghost follows the cursor.
- **Live sync** (`state/live.ts`): served mode is detected by `GET /api/files`; when no document is open (an empty
  folder) the first `hello`, `files` or `changed` event that shows a `.up` file opens it (`?file=` first) and fits
  it to the view (`editor/test/serve-late.mjs`); changes arrive on
  `EventSource('/api/events')` and go through `replace`; new nodes fade and slide in, staggered in paint order
  (about 300 ms per screen); saves are `PUT /api/file` 350 ms after the last edit. Images dropped into the
  served editor are written with `PUT /api/asset?path=images/NAME`.
- **Static build**: `editor/dist` holds the bundle, `underpaint.wasm`, the demo documents (`demo/index.json`) and
  the fonts; documents save to `localStorage` and download as `.up`.

## 7. Live server and native window

`underpaint open FILE|DIR` (and the MCP `canvas` tool) start one local server per directory on 127.0.0.1. A
lock file `$TMPDIR/underpaint-servers/<hash of the directory>.json` holds `{root, port, pid, url, started}`; a
second `open` or `canvas` for the same directory checks it with `GET /api/info` and reuses that server (a stale
lock is removed). The MCP `canvas` tool starts `underpaint open DIR --serve --idle-exit 120 --quiet` detached and
returns `http://127.0.0.1:PORT/?file=<relative path>`; it never opens a browser or window itself. A server
started with `--idle-exit MIN` stops by itself after MIN minutes with no event-stream client and no request.

| route | |
|---|---|
| `GET /` | the editor (embedded `editor/dist`); without it, a built-in live viewer (file list, page tabs, board) |
| `GET /api/info` | `{app: "underpaint", version, root, port, pid}` |
| `GET /api/files` | the `.up` files in the directory (4 levels deep; hidden, `node_modules`, `target`, `export`, `dist`, `build` skipped) |
| `GET /api/file?path=` / `PUT /api/file?path=` | read / write a document (`.up` or `.json`, UTF-8; writes are atomic) |
| `GET /api/events` | server-sent events: `hello` with the file list, then `{"type":"changed","path","text","by":"agent"\|"editor"}` and `{"type":"files","files"}`; `: ping` every 15 s |
| `GET /api/asset?src=` | images, fonts (`font:Inter`) and files under the directory |
| `PUT /api/asset?path=` | write an image or font dropped into the editor under the root (png, jpg, webp, gif, svg, ttf, otf, woff, woff2; the folder is created; paths outside the root are refused) |
| `GET /api/pages?path=` | `[{name, screens: [{name, w, h}]}]` |
| `GET /api/render?path=&page=&screen=&scale=&overlay=&board=` | PNG of one screen, or a board of a page |
| `GET /api/check?path=` | the check reports as JSON |
| `POST /api/export?path=&node=\|screen=&target=` | write an export to `export/<screen>/` and return the file list; `node` may be a numeric node id (its screen is exported) |

Requests must carry a `Host` of 127.0.0.1, localhost or [::1] with the server's port; non-GET requests with an
`Origin` from elsewhere are refused. `by` is `editor` when the bytes match the last `PUT`, else `agent`. The
server polls file modification times every 150 ms, so any writer (the MCP server, an editor, `vim`) shows up
live. The native window (cargo feature `window`, default on) is a `wry` webview on the same URL on macOS and
Windows; on Linux it is built only with `RUSTFLAGS="--cfg underpaint_gtk"` (WebKitGTK), otherwise Linux and
`--browser` open the default browser. `--serve` serves without any window or browser.

## 8. Agent interface

CLI (all commands take `--json` where it makes sense). Parse errors are all reported at once, each as
`file:line: message` with the source line; `--json` gives `{"ok": false, "parse_errors": [{line, message}]}` and
exit code 2.

```
underpaint render FILE [--screen S,T] [-o out.png|out.svg] [--scale 2] [--overlay] [--width 375] [--modes all|light,dark]
underpaint render FILE --page [NAME] [-o board.png]      every screen of a page side by side, with titles
underpaint check  FILE [--screen S] [--json] [--only a,b] [--png overlay.png] [--width 375] [--modes all]
underpaint export FILE [--screen S] --to html|react|swiftui [-o DIR]
underpaint open   FILE|DIR [--browser] [--serve] [--port N] [--idle-exit MIN] [--quiet]
underpaint patch  FILE OPS.json [--dry-run]     underpaint fmt FILE [--write]     underpaint diff A B
underpaint import figma FILE.json [-o out.up]
underpaint kit | icons [Q] | images [Q] | fonts | guide [topic] | guide --list | mcp [--log FILE] | bench FILE
```

`--width` lays a screen out again at another width (the screen and its root become that wide). `patch` runs
the core ops (`crates/core/src/ops.rs`) in order, all or none; a `replace` op whose `find` matches the file
text once is applied to the text as written (so it works while the file does not parse), otherwise to the
canonical print. If the file parsed before and the result would not, nothing is written and the parse errors
come back. A file that parses is stored as the canonical print (`fmt`) by `patch` and by MCP `write`, so a
later edit in the editor, which also saves the canonical print, diffs as the lines it really changed.

Token and theme ops (`crates/core/src/brand.rs`, called from `ops.rs`; each returns notes that `patch` prints):

- `{"op":"token","name":"accent","value":"#C2410C"}` is mode-aware. It sets the first mode's value and fills
  every other mode in force (the document's `modes=`, else the built-in kit's, which the block then adopts): a
  value from `"values": {"dark": "#F97316"}`, else one derived from the token's own old light-to-dark pair when
  it had one, else the value resolution would derive from the kit (section 11), else the same value (written
  once). The table stays in the canonical column layout because the AST is printed again. `"mode": "dark"`
  still sets one mode only; `"value": null` deletes the token. With `"values"` and no `"value"` the first mode
  keeps its current value (or takes `values`' first-mode entry), so `{"op":"token","name":"tile","values":{"dark":"#25342A"}}`
  adds a dark value; a token op with neither is an error, never a silent delete. The note lists the value per mode
  and the contrast of every pair the token is in.
- `{"op":"theme", "accent":"#C2410C", "font":"Manrope", "title_font":"Fraunces", "radius":12}`, each key optional,
  is the one call for a rebrand. It reads the document merged with the kit (`expand_kit`; file imports are not
  read) and writes document tokens and styles only:
  - `accent`: the family `accent`, `accent.soft`, `accent.ink`, `onAccent`, `focus`, plus every non-neutral token
    whose light value equals the old `accent`, `accent.ink` or `accent.soft` (`link`, `chart.1`, a document's own
    `tab.active`), for every mode. Light: `accent` is the given colour unchanged; `accent.soft` keeps the theme's
    soft lightness with the new hue and the theme's soft chroma scaled by the accents' chroma ratio (0.5 to 1.5);
    `accent.ink` keeps the theme's lightness offset below its accent (at most 0.12) and a chroma ratio of 0.6 to
    1.2, then is fitted to 4.5:1 on `accent.soft`, `bg` and `surface`; `onAccent` is the theme's value if it reaches 4.5:1 on the new accent, else white, else a
    near-black ink; `focus` is the accent at the theme's focus alpha. Other modes: the section 11 move from the
    token's old light value to its old value in that mode, applied to the new light value, then the contrast
    fit, in the order soft, accent, ink, onAccent (so `onAccent` adapts to the accent, as sage's dark mode does
    with dark text on a light accent). A given accent that misses 3:1 on `bg` is kept and reported as `(under 3)`.
    Neutrals tinted with the old accent: when the old accent has OKLCH chroma of at least 0.03 and the new hue is
    at least 10 degrees away, each of `bg`, `surface`, `surface2`, `surface3`, `line`, `line2`, `ink`, `muted`,
    `subtle` whose value in a mode has chroma of at least 0.006 and a hue within 50 degrees of that mode's old
    accent takes the new accent's hue at the same lightness and chroma (no chroma when the new accent is grey);
    `ink`, `muted` and `subtle` are then fitted to their pairs on the neutrals. Sage's green-grey paper becomes a
    warm paper under a burnt orange; coral's and graphite's untinted greys are left alone. The bench's rebrand
    left 105 of 215 UI elements green before this rule, because the agent trusted the op and the sage paper stayed.
  - `font` (and `title_font` for `display`, `title1..3` and any style in the display face when the theme's display
    and body faces differ): every type style (a style with `size`, `font`, `weight`, `lh` or `tracking`; a
    monospace style is kept) is written into the document's `styles` as the kit's full bundle with the new `font`,
    since a document style replaces the kit's bundle of that name; nodes with a written `font=` equal to an old
    family take the new one.
  - `radius`: `radius.card` becomes the value; `radius.xs..2xl`, `radius.control` and `radius.sheet` keep their
    ratio to the old card radius, rounded; a pill (999 or more) stays a pill.

  The notes list every token per mode, the styles written, the radii before and after, and the contrast of
  every pair touching a written token per mode.

MCP server (`underpaint mcp`, stdio JSON-RPC). It speaks both eras of the protocol: requests with
`_meta["io.modelcontextprotocol/protocolVersion"]` are handled statelessly (2026-07-28: `server/discover`,
per-request version and client capabilities, `resultType`), and `initialize` negotiates 2025-11-25, 2025-06-18,
2025-03-26 or 2024-11-05. Claude Code 2.1.355 uses the stateless form. `--log FILE` (or `UNDERPAINT_MCP_LOG`)
appends one JSON line per request with timing, arguments and result sizes.

| tool | |
|---|---|
| `guide(topic?)` | the agent guide; topics from `docs/guide/*.md` |
| `write(path, text, render=true, force=false)` | writes atomically, as the canonical print when it parses; returns all parse errors with source lines, or the check summary and the image |
| `read(path)` | numbered lines and the screen list |
| `patch(path, ops, render=true)` | core ops; returns what changed, defects fixed and new on the touched screens, and the image |
| `render(path\|text, screen?, page?, node?, overlay=true, scale=2, width?, modes?, out?)` | one screen, or a page board when no screen is given; `node` zooms into a layer; images are scaled to fit 1568 px and about 1.15 MP and say so; `out` writes the clean image (no defect boxes) |
| `check(path\|text, screen?, only?, width?, modes?)` | defects as text |
| `defect(path, id, screen?)` | one defect with a zoomed crop |
| `export(path, screen?, target, out?)` | writes code and returns the file list |
| `canvas(path)` | starts or reuses the live server and returns its URL |
| `icons(query)` | names per query word; an empty query lists every icon |
| `layout(path, screen?, width?)` | every node's box as JSON |
| `import_figma(path, out?)` | imports a Figma REST file JSON and reports what it made |

**Modes.** `modes` (`"all"` or a list; CLI `--modes`) resolves every chosen screen once per token mode through
`model::resolve_frames`, leaving the document untouched; a screen or frame with its own `mode=` keeps it. Checks
run per mode with that mode's token values and are grouped by mode, then screen. `render` returns one board with a
row per mode. When `out` is a folder (an existing one, or a path without an image extension) it writes
`<screen>.png` for the document's first mode and `<screen>-<mode>.png` for the others; a `.png` `out` gets the
clean board. A document without modes is drawn once under `"all"`. Without `modes`, a folder `out` gets one clean
`<screen>.png` per drawn screen, so saving every screen takes one call, not one call per screen.

**Patch errors** (`crates/core/src/advise.rs`, used by CLI and MCP `patch`, not by the editor). `set`, `unset` and
`text` fail on a prop the target certainly lacks: the same rule as the unknown-property check (parameters,
properties, `layer.prop` overrides), plus a dotted key on a node that is not a component instance. A prop already
in the file can always be removed. The message gives the closest match, the parameters with variants and at most
12 layers. A path that does not resolve lists the children, closest first. Children written under an instance are
addressed by path (`home/page/TabBar/TabItem[1]`). A `replace` whose `find` matches nothing is applied if it
matches exactly once with runs of spaces inside lines collapsed; otherwise the error shows up to three closest
lines with numbers.

**Edits made outside the agent** (`crates/cli/src/seen.rs`). A person edits the file in the editor while the agent
is away, and an agent that then writes the whole file from memory would erase the work. The server keeps the text the agent has seen in `<folder of the file>/.underpaint/seen/<file name>`
(the folder carries a `.gitignore` of `*`); only `read`, `patch` and a successful `write` (forced or not) update it,
while `render`, `check`, `defect`, `layout` and `export` create it when there is none and otherwise leave it, as
`import_figma` always does. The copy outlives the server process and the session. Before such a call a file that differs from that copy was
changed outside (comparison of canonical prints, so layout of the text alone does not count). The change is
described by `diff::diff_docs`, a semantic diff of the two documents by node path: text, props, kind and name
changes, moves, reorders, added and removed layers, pages, tokens, styles and components; layers are matched by
identity of their subtree first, then name, content and props, so an inserted unnamed sibling is one addition.
When either text does not parse, changed lines are listed instead. `write` refuses and lists the changes unless
`force` is true or its text is what the file already holds; every other tool runs and starts its reply with
"Changed outside since you last saw this file ... Keep these changes." A refusal or a note leaves the copy alone, so the note repeats and `write` stays refused until the agent reads or patches. `import_figma` refuses the same way
for an `out` file that was changed outside. `render` and `check` of `text` touch no file. The live server never
lists, serves, renders or writes anything under `.underpaint/`.

Agent sessions are measured with `tools/agent_session.py` (Claude Code headless, only this MCP server, no user
or project settings): transcript, wall time, turns, tool calls, tokens, the images the agent saw, and the
final renders go to `gallery/<product>/<screen>/session/`.

The harness checks the session's init event before the agent does anything and stops the run as failed (exit 3,
`guard` in `session.json`) when it lists an MCP server other than the run's own, a tool outside that server, a
plugin that is not a Claude Code built-in (`cc-plugin-*` from `@builtin`), a skill outside the built-in list in
`BUILTIN_SKILLS`, an agent outside `BUILTIN_AGENTS`, or any skill, agent or command that is namespaced
(`plugin:name`) or named like something in the user's `~/.claude/skills`, `commands`, `agents` or installed
plugins. A missing skills or plugins list also fails. `--guard-only` starts a session, checks its init event and
stops it, so the guard can be tried on a new Claude Code version without a run; `tools/guard_test.py` checks the
gallery's own init events pass and 17 altered ones fail.

Figma import (`crates/core/src/import/figma.rs`) reads the JSON of `GET /v1/files/KEY` (best with
`?geometry=paths`) or `/v1/files/KEY/nodes` and prints a version 2 document: each canvas is a `page` with its
background; top-level frames become screens at their canvas positions (sections are flattened); auto layout
becomes `row`/`col` with padding, gap, `justify`, `align`, wrap, and `fill`/`hug` sizing from `layoutSizing*`
or `layoutGrow`/`layoutAlign`; other frames and groups become `free` with `x`/`y` and `ch`/`cv` constraints;
rectangles, ellipses and lines map to shapes, vectors and boolean results to `path d= vw= vh=` from
`fillGeometry`/`strokeGeometry`; text keeps its style, style overrides become `span`s; solid, linear and radial
paints become `fill` values (first on top), strokes `stroke=w,colour[,align]` with `sides` and `dash`, effects
`shadow`/`inner`/`blur`/`bgblur`; fill, stroke and effect styles become tokens and text styles become `styles`
entries. A component set becomes one `component` with variant properties and `when` blocks (split into one
component per variant when variants differ in structure or text); text layers become text parameters, boolean
properties `visible={param}`. Instances become component instances with their variant, changed texts and layer
overrides, or plain frames when they differ in structure or come from a library. Image fills point at
`images/<imageRef>.png`. What it cannot keep is listed as notes: masks, even-odd fill rule (no `rule=` prop
yet), angular and diamond gradients (drawn radial), per-side stroke widths, grid auto layout.

## 9. Code export

- **HTML/CSS**: flexbox and grid matching the layout, CSS custom properties for tokens (one class per mode),
  `@font-face` for the bundled fonts used, inline SVG for icons, shapes and charts, images copied next to the page.
  When the modes include one named `dark` (not the first), `mode_rules` also writes its colour values under
  `@media (prefers-color-scheme: dark) { :root { ... } }` (inside `@layer base` for Tailwind), so the exported app
  follows the system setting; a screen or frame with `mode=` keeps its `.mode-NAME` class, which sets the
  variables on that element and wins for its subtree. Derived dark values (section 11) are in both.
- **React + Tailwind**: a runnable Vite project (`package.json`, `index.html`, `src/main.tsx`,
  `src/screens/*.tsx`, `src/components/*.tsx`, `src/index.css` with `@import "tailwindcss"` and `@theme`
  tokens). Components become React components; variants become props. Exact sizes use arbitrary values
  (`w-[343px]`); token values use the theme names (`bg-surface`, `text-ink`, `rounded-lg`).
- **SwiftUI**: one view per screen, `VStack`/`HStack`/`ZStack`/`Grid`, fonts and colours from an asset
  extension.
- **Grid and free frames**: `grid` becomes CSS grid (`grid-template-columns` with `px`, `minmax(0, Nfr)`
  and `auto` tracks, `grid-column`/`grid-row` for spans and lines, `justify-items`/`align-items` from
  `justify`/`align`). Children of a `free` frame are absolutely positioned; `ch`/`cv` become `right`,
  `left`+`right`, `calc(50% + offset)` or percentages of the written size.
- **Assets**: library photos are copied as their original JPEG bytes; `art:` sources are rendered to PNG at 2x.
  The Vite project uses `base: "./"` and relative `images/` paths, so the build works under any path.
- **Browser export**: `up_export_code(handle, node, target)` (target `html`, `html-inline`, `react`, `css`,
  `tailwind`) returns `{"ok", "files": {path: text}, "binary": {path: base64}, "need": {"fonts", "library"}}`.
  The document's `use` lines are resolved first (built-in kit only). `need` lists fonts and photos the lazy
  build has not loaded yet; the editor fetches them and exports again. Output for the same document is the
  same as `underpaint export`, except for the pixels of rendered `art:` images.
- **Pixel check**: `oracle/pixeldiff.mjs` renders each gallery screen with the core, screenshots the exported
  HTML and the built React app in Playwright Chromium at the same size and scale, and reports the share of
  pixels that differ by more than 10 % (per channel) and the mean difference.

Share of pixels that differ by more than 10 % from the canvas render, in percent (`node oracle/pixeldiff.mjs`, Linux, Playwright Chromium):

| case | html 1x | html 2x | react 1x | react 2x |
|---|---|---|---|---|
| 01-flex | 0.11 | 0.12 | 0.11 | 0.12 |
| 02-text | 1.19 | 0.64 | 1.19 | 0.64 |
| 03-paint | 0.21 | 0.12 | 0.21 | 0.12 |
| 04-shadow | 0.11 | 0.09 | 0.11 | 0.09 |
| 05-stack-abs | 0.23 | 0.13 | 0.23 | 0.13 |
| 06-images | 0.22 | 0.16 | 0.22 | 0.16 |
| 07-icons | 0.24 | 0.14 | 0.24 | 0.14 |
| 08-semantic | 0.47 | 0.30 | 0.47 | 0.30 |
| 09-grid | 0.26 | 0.11 | 0.26 | 0.11 |
| 10-free | 0.08 | 0.03 | 0.08 | 0.03 |
| 11-phosphor | 0.21 | 0.07 | 0.21 | 0.07 |
| 20-banking-home | 0.41 | 0.28 | 0.41 | 0.28 |
| 21-music-player | 0.37 | 0.21 | 0.37 | 0.21 |
| 22-dashboard | 0.18 | 0.12 | 0.18 | 0.12 |

Also measured: the 40 corpus screens at 1x average 0.448 % (worst 1.147 %), React and HTML identical; `tsc` + `vite build`: 55/55 projects pass tsc + vite build (57/57 on 23.12, plus 10/10 kit showcase and the four gallery products and fern; an icon parameter whose map holds `null` for an empty value is read as `ComponentType<SVGProps<SVGSVGElement>> | null`, so a kit `Chip` used only without icons type-checks); components 74 of 86 defined, 305 component calls. Boxes of `export --to html --annotate` against `underpaint layout` over export cases, corpora and demo: 3102 of 3116 within 1 px; the rest are rotated nodes (browser bounding box) and `visible=false` nodes.

### Token variables across modes

A resolved colour does not name its token: `surface` and `onInverse` are both white in light and differ in dark.
Before any target writes a file, `export/modes.rs` lays each screen out once per mode and gives every colour of every
node the token whose values equal the node's colour in all modes (only in its own mode under a `mode=` override). The
first such token in document order wins, so output without a collision is unchanged. A colour that differs between
modes and matches no token gets its own variable `--color-mix-N`; a constant one with no matching token stays a
literal. The choice travels inside the scene: a sub-quantum fraction of the red channel indexes `Theme::pins`, which
keeps `hex()` and every 8-bit comparison unchanged and makes two equal light values with different tokens unequal, so
text colour inheritance stays right. Span colours and shadows use a variable only when they differ between modes.
So do inline SVG paints of shapes, paths and charts (chart series, grid, area gradient), gradient stops and inner
shadows: the SVG element gets `style="fill: var(--color-x)"` (`stroke`, `stop-color`; a style object in JSX) in place
of the attribute, and stays literal otherwise. A chart colour derived by lowering alpha (area fill, halo, muted bars,
donut ramp) keeps its token's variable and carries the factor in `fill-opacity`, `stroke-opacity` or `stop-opacity`.
When a node's shadow layers differ between modes in number or geometry (`shadow.1` of most kit themes), the export
writes the union of the layers, each transparent in the modes that do not have it, so one `box-shadow` of variables
serves every mode.

## 10. Checks

Version 1 checks stay (overflow, clipped, truncated, overlap, contrast, touch-target, off-grid, spacing,
outside, alt-text, missing-image, syntax; an unknown icon is reported as `missing-icon`, not `syntax`). The checker lives in `crates/core/src/checks/`, one module per
family. `Engine::check_loaded` builds a `Context` from the document (spacing, radius, type and colour tokens,
the screen's `responsive=` and whether `target=` was written) and a closure that lays the screen out again at
another width (`layout::layout_at_width`); `checks::run` without a context keeps the version 1 behaviour.
New checks, all warnings unless marked:

| check | what it measures | fix it proposes |
|---|---|---|
| `align` | an icon in a row with `align=start/end` more than 3 px off the centre of the row's first text line; texts of different sizes side by side whose baselines differ (row not `align=baseline`); a button's content more than 2 px off its vertical centre, or more than 3 px off its horizontal centre when the button is compact; an absolute badge with text floating 1 to 40 px outside its parent; one left edge in a column or one edge or centre among repeated cousins (3 or more matching siblings or instances) that misses the shared line by 0.6 to 3.5 px | `align=center`, `align=baseline`, `justify=center` or equal padding, `y=-h/2`, or the padding/size change that puts the edge back on the line |
| `scale` | gaps and paddings off the spacing tokens (with 3 or more `space.*`/`spacing.*`/`gap.*` tokens; without them off-grid keeps the 4 px rule), radii off the radius tokens (2 or more), font sizes inside the type scale's range that match no type token (3 or more) | the nearest token value, by name |
| `rhythm` | a parent whose 3 or more gaps are all different; a text touching a painted block or image (ink gap under 4 px); sibling cards with different radii; sibling buttons in a row with different heights; instances of one component under one parent with different heights or padding; hugging sibling cards in a row with heights that differ by 2 px to 25 % | one gap value, `gap=`, one radius, one height, `align=stretch` |
| `responsive` (error) | overflow, clipping, overlap or a node past the screen edge that appears only when the screen is laid out at the ends of `responsive=` or at 375 (truncation and running past the bottom are warnings) | the version 1 fix for the defect, with the width it breaks at in `needed` |
| `hierarchy` | the main heading (a uniquely placed text named title/heading/headline/hero/h1-h3, not inside a control) under 1.2x the body size and not bolder by 200; more than 6 font sizes on a screen; more than 3 font families on a screen | a size of 1.2x body or more, the sizes to merge |
| `palette` | a colour written on one line only, not a token, within ΔE2000 5 of a chromatic token colour or 1.5 of a neutral one (without colour tokens: of a colour used on 3 or more lines, ΔE 3) | the token or colour to use |
| `measure` | a wrapped paragraph (24 px or smaller, 2 or more lines) averaging more than 80 characters per line, or under 20 over 3 or more lines | a `w=` or `maxw=` giving about 66 or 45 characters |
| `safe-area` | text, icons, controls or non-background images inside the status bar or home-indicator area of a fixed-height phone screen, 4 px deep or more. Insets: 54/34 for 393x852, 402x874, 430x932, 440x956; 47/34 for 390x844, 375x812, 360x780, 428x926; 20/0 for 375x667, 320x568, 414x736; 24/16 for common Android sizes. A drawn status bar (a frame named `status*`, or a time like "9:41" in the band) counts as chrome | `pt=`/`pb=` on the frame that owns the padding, or a status bar row |
| `balance` | on a fixed-height screen at least 400 px tall, an empty vertical band over half the height (the content is bunched at one end) | spread the sections, anchor the actions at the bottom, or `h=hug` for a scrolling page |
| `token-contrast` | a colour pair of the kit (section 11) below its ratio in any mode, when the document writes one of its two tokens and the screen uses one of them; the message names the mode and says when the value was derived | the written token's value that passes (keeping its other pairs), as a ready `token` op |

Grid parents are read as rows and columns of cells, not as a column: mixed-gap and near-miss gap rules skip
them (the gaps are `colgap`/`rowgap` by construction), touching compares each cell with its right and lower
neighbour, `rhythm` reports hugging cards of different heights in one row and cards narrower than the others in
an equal-column grid, and `colgap` is checked against the spacing scale. Inside `free` frames the children are
placed by hand, so gap rules, instance heights and the grid check of their `x y w h` are skipped.

Not flagged on purpose: a single sibling card that is at least 120x120 and the only one with a different fill,
stroke or shadow (a highlighted plan) is left out of `spacing` and `rhythm` comparisons; two buttons that differ
only in colour (primary and secondary) are not a defect; `align` stays quiet on nodes `spacing` already
reported. An unknown family counts as Inter, the face it is drawn in.

Touch targets: `target=` on the screen sets the size. Without it the target is 44, except on desktop screens
(1280 wide or more, or 1024 wide or more and landscape or `h=hug`), where it is 24 (WCAG 2.2 AA, 2.5.8).

Each defect keeps the version 1 shape: `id`, `check`, `severity`, `path`, `other`, `line`, `rect`, amount in
`px` or `ratio`, `needed`, `message`, and a `fix` with concrete values. New: `marks`, a list of geometry the
overlay draws and agents can read, each `{"kind":"measure","from":[x,y],"to":[x,y],"label":"12"}`,
`{"kind":"guide","from":[x,y],"to":[x,y]}` (the shared line an edge misses) or `{"kind":"ref","rect":[x,y,w,h]}`
(the node it is compared with). Text output and the overlay say "0 defects found" for a clean screen, never
that every check passes.

Corpora: `tests/corpus-tuning` (planted defects, tuned on), `tests/corpus-holdout` (written blind before the
first run), `tests/corpus-clean` (real-app-like screens that must give no errors and few warnings),
`tests/corpus-real` (screens agents produced in review runs of an earlier version of the renderer). `tools/eval.py FOLDER` scores a
folder against its `// expect: check path` lines.

## 11. Built-in kit

`use "underpaint:kit"` gives tokens (colour roles in light and dark: `bg`, `surface`, `surface2`, `surface3`,
`ink`, `muted`, `subtle`, `line`, `line2`, `accent`, `accent.soft`, `accent.ink`, `onAccent`, `link`, `success`,
`warning`, `danger` with `.soft` and `.solid`, `inverse`, `onInverse`, `focus`, `scrim`, `glass`, palettes and
`chart.1..5`), a type scale `font.xs..font.7xl` (11 to 69, ratio 1.2), spacing `space.0..space.24`, radii,
two-layer shadows `shadow.1..shadow.4`, named styles (`display`, `title1..3`, `headline`, `body`, `footnote`,
`label`, `caption`, `overline`, `numeral`, `mono`, `card`, `panel`) and 34 components with variants (StatusBar,
HomeIndicator, Button, IconButton, Input, Search, Select, Checkbox, Radio, Switch, Segmented, Segment, Tabs,
Tab, Chip, Badge, Avatar, AvatarGroup, Card, SectionHeader, ListRow, NavBar, TabBar, TabItem, SidebarItem,
TableHeader, TableRow, Stat, Progress, Slider, Toast, Sheet, EmptyState, Kbd). Themes switch the whole kit:
`use "underpaint:kit/THEME"` with `graphite` (default), `onyx`, `coral`, `linen`, `sage`, `pop`; `underpaint kit`
and the MCP `kit` tool list them. Sources: `kit/kit.up`, `kit/themes/*.up`; sheets in `kit/previews/`, screens
in `kit/showcase/`.

Core modules owned by the kit:

- `kit.rs`: the kit and themes embedded with `include_str!`; `Engine::parse_with` resolves `use "underpaint:..."`
  through `kit::sources(path)` before touching the file system. `kit::listing()` feeds `underpaint kit`.
- `icons.rs`: Lucide and Phosphor packed by `tools/build_icons.py` into `assets/icons/lucide.z` (147,192 bytes,
  2,204 icons, 329 aliases) and `phosphor.z` (818,686 bytes, 1,512 icons x 6 weights), zlib, inflated lazily on
  first use. API: `lookup(name)` (exact, prefixes `lucide:` and `ph:`, weights, aliases), `resolve(name)` (lookup,
  else the closest by meaning), `substitute(name)`, `search(query, limit)`, `listing(query, limit)`, `draw(...)`
  for raster, `svg_group(...)` and `svg_element(...)` for SVG and HTML. An icon is a list of parts with a view
  box (24 or 256), stroke or fill, and opacity (Phosphor duotone).
- `art.rs`: `parse(src)`, `with_colors(src, colors)`, `render_src(src, w, h, scale)`; seven kinds drawn on
  low-resolution OKLab fields upsampled with grain and dithering. Measured on a shared AMD EPYC Linux machine at 786x1704 px (a phone
  at 2x), release build, load average about 109: aura 81 ms, grain 72, blobs 89, waves 100, rings 220, grid 139, noise 129. The renderer
  draws art, on an image node or as a paint fill, at the node's device size (capped at 4096 px a side); layout uses a 256 px placeholder.
- `library.rs`: `assets/library/manifest.json` (name, size, alt, tags) plus 42 JPEGs embedded with
  `include_bytes!` under the default `embed-library` feature (2,510,397 bytes in total); `bytes(name)`,
  `register(name, bytes)` for builds without the feature (a smaller wasm bundle can fetch the files and register them),
  `search(query)`, `listing(query)`, `hint(name)`. `tools/build_library.py` resizes and encodes the generated
  sources and rewrites the embed list.

Guide: `AGENTS.md` (printed by `underpaint guide` and the MCP `guide` tool) teaches only what the binary draws.
`underpaint guide TOPIC` prints `docs/guide/TOPIC.md`: `taste`, `icons`, `images`, `kit` (the built-in kit and
themes), `patterns` (screen recipes taken from `kit/showcase/`) and `format` (version 2 syntax with a runnable
example). Every runnable example in them is checked with the release binary before a change lands.

Theme layering: `use "underpaint:kit/NAME"` parses the kit, then the theme on top of it (the theme's tokens and
styles win), then merges that into the document (the document's own tokens and styles win).

**Derived modes** (`model::merge_docs` calls `brand::derive_missing`). When a token of the importing document has
fewer values than the modes in force and the imported kit or theme has a value for that name in a missing mode
(modes are matched by name, else by position when both lists are as long), the missing value is derived instead
of repeating the first one. Only a literal colour is derived: a `$reference` resolves per mode as before, and
numbers, shadows and tokens the import does not have keep one value for every mode. The derived values go into the
merged document's token values, so render, check, the wasm light/dark switch (`expand_kit`) and the code export
(`Theme::from_doc`, its `.mode-dark` rules and its `prefers-color-scheme: dark` block) all read the same colours;
the document text is untouched. `Tokens.imported` lists the names that came from imports, `Tokens.derived` the
(name, mode) pairs that were derived.

The move, in OKLCH, from the kit's light value K0 to its value K1 in that mode, applied to the author's light A:

- lightness: `L = K1.L + (A.L - K0.L) * (1 - 2f)`, where `f = min(1, |K1.L - K0.L| / |swing|)` and `swing` is the
  kit's `bg` lightness change between the two modes (0.8 without a `bg`). A token that stays put keeps the
  author's offset (`f = 0`, e.g. onyx's lime accent); a token that swings as far as the page (surfaces, `ink`,
  `accent.soft`) mirrors it, so an author's slightly deeper tint in light is a slightly deeper tint in dark;
- a neutral kit token (chroma under 0.03 in both modes) that moves against the page, like graphite's ink-coloured
  `accent`, says nothing about where a coloured value belongs, so a chromatic author colour (chroma 0.05 or more)
  keeps its own lightness there (`L = A.L`) and only the contrast fit moves it;
- chroma: `C = A.C * (K1.C + 0.02) / (K0.C + 0.02)` (unchanged for a neutral kit token); hue: the author's; alpha:
  `A.a * K1.a / K0.a`;
- when the sRGB gamut would cut that chroma by more than 15 %, the lightness moves (by at most 0.1) towards the
  nearest lightness that holds 85 % of it, so a dark-mode accent stays saturated instead of turning pastel;
- then the contrast fit: the lightness moves in steps of 0.002, nearest first, until every pair the token is in
  reaches its ratio plus 0.03 against counterparts that are final, with chroma cut back to the gamut at each step.

Tokens are derived in a fixed order, backgrounds first (`bg`, `surface*`, `accent.soft`, the `.soft` tones,
`inverse`, `accent`) and text after (`accent.ink`, `onAccent`, `ink`, `muted`, `subtle`, `link`, the status
colours, `onInverse`), so a derived text colour is fitted to the derived background it sits on, and a derived
background is fitted to the kit's text colours it carries.

Pairs, taken from how the kit's components use the tokens (`brand::PAIRS`), each tested in every mode:

| text or mark | on | ratio | where the kit puts it |
|---|---|---|---|
| `ink` | `bg`, `surface`, `surface2`, `accent.soft` | 4.5 | content; secondary buttons; tinted cards |
| `muted` | `bg`, `surface`, `surface2`, `accent.soft` | 4.5 | secondary text, section actions, hints |
| `subtle` | `surface` | 4.5 | placeholders in Input and Search |
| `link` | `bg`, `surface` | 4.5 | links |
| `accent.ink` | `accent.soft`, `bg`, `surface` | 4.5 | accent Badge, accent ListRow tile, ghost Button |
| `onAccent` | `accent` | 4.5 | primary Button, solid IconButton, selected Chip, Checkbox, Switch knob |
| `accent` | `bg`, `surface` | 3 | non-text: Switch track, Progress, active Tab bar and TabItem, focus |
| `success`, `warning`, `danger` | their `.soft` | 4.5 | Badge and Stat tones |
| `onInverse` | `inverse` | 4.5 | Toast |

Measured on the six themes (`python3` over `kit/themes/*.up`): every pair passes except coral dark
`onAccent/accent` 3.01, onyx light `accent/bg` 1.18 and `accent/surface` 1.30 (a lime fill under dark text by
design) and `success/success.soft` 4.39, pop light `accent/bg` 2.93. The `token-contrast` check reports a pair only
when the document writes one of its tokens, so these kit values are not reported on documents that leave them
alone.

## 12. Measurements

Every number in the README comes from a script in `oracle/` or `tools/`, with the machine named, except the agent
bench, whose harness is kept outside this repository and whose method is written out below. This section
records each method and result as they are made.

### README numbers (2026-12-22)

| number | value | method |
|---|---|---|
| Underpaint binary, macOS arm64 | 20,764,064 B (21 MB) | `ls -l target/release/underpaint` after `tools/build-wasm.sh` (with `wasm-opt -Oz`), `npm run build` in `editor/` and `cargo build --release -p underpaint` on main after round 5 (modes, theme op, derived dark values), 2026-12-23 (Rust 1.100.0, `lto = "fat"`, `strip = true`); the binary embeds the web editor, fonts, icons and image library, the same build the release workflow packages |
| Figma desktop, macOS arm64 | 292,973,510 B (293 MB) installed | Figma 126.13.7 for Apple silicon from Figma's official download (130,458,590 B zip), unzipped, `du -sb Figma.app`; the download was deleted after measuring |
| Gallery time per screen | 40 s to 100 s | `wall_s` in each `gallery/*/*/session/session.json`: wall time of one `claude -p` session from start to its result event, written by `tools/agent_session.py` |
| React vs canvas | per screen in `gallery/summary.json` | `oracle/pixeldiff.mjs` at 1x in headless Chromium: share of pixels where any channel differs by more than 10% between the built React app and the core render of the same frame |

### Agent bench against plain HTML (2026-12-23)

The same model builds one app twice: once with only the Underpaint MCP tools, once with only four tools for plain
HTML (`write_file`, `edit_file`, `read_file`, and `screenshot`, which renders a file in headless Chromium in light
or dark). Three prompts go into one chat session, in order:

1. "Design Fern, a plant shop app for iPhone (390x844), as six screens: onboarding, home, plant list, plant detail,
   checkout and profile. Give the whole app one consistent design system."
2. "Rebrand Fern: the brand colour becomes burnt orange #C2410C and the font becomes Manrope everywhere."
3. "Add a dark mode for every screen."

Between prompts 1 and 2 a person makes two edits: the largest headline on home becomes "Hello, Dana", and the second
row of the main list on profile moves to the top. In the Underpaint arm a script makes them through the editor UI;
the HTML arm has no editor, so the same edits are made in its source files. Both arms kept both edits in every run.

- Agent: Claude Code 2.1.356 headless (`claude -p`), `--model sonnet` (claude-sonnet-5-6 in every session), only
  the arm's MCP tools allowed; a guard read each session's tool list and transcript and found no other tool used.
  Underpaint at commit e3ea0af. Sessions ran on a shared AMD EPYC Linux machine, at most three starts an hour;
  HTML run 1 is from the night of 2026-12-22 with the same harness, model and Claude Code version.
- Time and cost: `duration` and `total_cost_usd` of each step's result event; tool errors are tool results marked
  as errors in the transcript.
- Consistency: every screen is opened in Playwright Chromium at 390x844 (the HTML arm's own files; the Underpaint
  arm's `export --to html`) and the computed styles of visible elements are read. Font sizes and spacing values
  (non-zero padding and flex or grid gaps) are counted as distinct values over all six screens. Contrast compares
  each text colour with the median pixel behind its first line, taken from a second screenshot with all text made
  transparent, against WCAG AA (4.5:1, or 3:1 for 24 px and up, or 18.66 px bold). Dark mode is the same pass with
  `prefers-color-scheme: dark`.

Median of 3 runs per arm, lowest to highest in brackets:

| measure | plain HTML | Underpaint |
|---|---|---|
| whole session, wall time | 245.7 s (228.5 to 285.2) | 170.3 s (123.6 to 233.4) |
| whole session, cost | $0.99 ($0.91 to $1.15) | $0.66 ($0.50 to $1.05) |
| turns | 114 (95 to 125) | 29 (25 to 36) |
| tool errors | 0 (0 to 1) | 3 (0 to 5) |
| font sizes, after each prompt | 13 (12 to 16) | 7 (7 to 7) |
| spacing values, after each prompt | 16 to 17 (14 to 18) | 10 (10 to 10) |
| border radii | 4 | 8 |
| contrast failures, light, after prompt 1 / 2 / 3 | 5 (2 to 10) / 1 (0 to 9) / 1 (0 to 9) | 0 / 0 / 0 |
| contrast failures, dark | 0 (0 to 1) | 0 (0 to 0) |
| screens dark after prompt 3 (mean luminance under 0.35) | 6 of 6 | 6 of 6 |

The Underpaint tool errors are the agent's own mistakes in prompt 1, each answered with a message that pointed at
the fix (the closest lines, or the valid settings). In the run with five, two were `replace` blocks copied at the
wrong indentation and the next two were retries of the same edit. `replace` now matches across an indentation shift
(§3); replayed with it, that session's patches fail twice instead of five times, if the agent sent the same later
patches. The picture in the README is run 1, the median Underpaint run.

### Core milestone 1 (2026-12-22)

Machine: a shared AMD EPYC Linux machine (x86_64, 128 cores), headless Chromium 161.0.8219.4 (Playwright headless shell),
release wasm built with `cargo build --release --target wasm32-unknown-unknown -p underpaint-wasm` (Rust
1.100.0, `lto = "fat"`, `opt-level = 3`). Script: `node tools/wasm-smoke/run.mjs`; three runs.

| measure | run 1 | run 2 | run 3 |
|---|---|---|---|
| wasm size | 3,650,604 B (1,424,025 B gzip -9) | | |
| load and instantiate | 96.6 ms | 51.4 ms | 92.5 ms |
| `open` demo/login.up | 5.1 ms | 3.6 ms | 4.3 ms |
| login render tree, 24 nodes, median of 30 | 1.0 ms | 1.0 ms | 0.9 ms |
| 12 corpus screens in one page, 689 nodes, 370 KB JSON: render tree median of 20 | 14.0 ms | 12.2 ms | 16.4 ms |
| same, first call (cold caches, 13 images decoded) | 188.8 ms | 200.0 ms | 304.2 ms |
| `JSON.parse` of that tree, median | 1.3 ms | 1.4 ms | 1.7 ms |
| drag step on that page: `apply` with a merge key + render tree + parse, median of 30 | 15.2 ms | 13.0 ms | 16.8 ms |
| `png` of the login frame at 2x | 99.0 ms | 85.3 ms | 108.4 ms |

Native, same machine, release (`cargo test --release -p underpaint-core --test roundtrip -- --ignored`): the 12
screen page takes 10.1 ms median (resolve 2.2 ms, layout 4.5 ms, the rest JSON output). Before decoded images
were cached it took 93.6 ms, 88 ms of it decoding the same JPEGs on every call.

**Editor frame time** (`editor/test/perf.mjs doc:tests/corpus-tuning/05-dashboard.up:23`, 22.12.2026, Apple
M4 Max, Chromium 161 headless, 1440 x 900 at DPR 2). The page is 23 dashboard screens on a 4-column grid,
2,967 render nodes, opened in the real wasm core. Each script dispatches one wheel event per animation frame
for 300 frames; the interval is measured between `requestAnimationFrame` callbacks, the draw time is the
canvas work inside one frame.

| script | vsync on: interval p50 / p95 | frame-rate limit off: interval p50 / p95 | JS draw p95 |
|---|---|---|---|
| zoom around the cursor, 2% to 25,600% and back | 16.7 / 16.7 ms | 1.6 / 6.5 ms | 0.3 ms |
| pan at fit-all (12.6%) | 16.7 / 16.7 ms | 1.3 / 2.5 ms | 0.2 ms |
| pan at 100% | 16.7 / 16.7 ms | 5.5 / 6.6 ms | 0.1 ms |

With vsync on no frame was dropped (max interval 16.8 ms). Re-rendering all 23 frames sharp after the cache is
cleared took 12 ms of canvas work.

**Editor against the core** (`oracle/editor_vs_core.mjs --scale 2 tests/corpus-tuning/*.up
tests/corpus-holdout/*.up`, same machine). Each top-level frame is drawn by the editor's Canvas 2D renderer
and by `up_render_png` at scale 2 with the same images loaded, and compared pixel by pixel: 32 screens, on
average 0.082% of pixels differ by more than 10% of the channel range (worst 0.198%, `07-profile`), mean
absolute difference 0.059%. The differences are anti-aliasing at glyph and image edges.

### Core milestone 2: lean browser core (2026-12-22)

Machine and toolchain as in milestone 1 (Linux build box, Chromium 161.0.8219.4 headless, Rust 1.100.0,
`lto = "fat"`, `opt-level = 3`, no `wasm-opt`). The wasm depends on the core with `default-features = false`:
Inter regular (880 KB), the Lucide and Phosphor icon packs (966 KB compressed), the kit and its themes are
embedded; the other 20 font files (6.0 MB) and the 42 library photos (2.5 MB) load at run time.

| measure | run 1 | run 2 | run 3 |
|---|---|---|---|
| wasm size | 5,335,447 B (2,615,862 B gzip -9) | | |
| of which code / data sections | 3,112,920 B / 2,217,761 B | | |
| load and instantiate | 52.4 ms | 53.0 ms | 52.3 ms |
| `open` demo/login.up | 3.6 ms | 3.2 ms | 3.2 ms |
| login render tree, median of 30 | 0.8 ms | 0.7 ms | 0.7 ms |
| 12 corpus screens, 689 nodes, 370 KB JSON: render tree median of 20 | 11.0 ms | 10.9 ms | 11.0 ms |
| same, first call | 124.5 ms | 119.8 ms | 121.7 ms |
| drag step (`apply` with a merge key + render tree + parse), median of 30 | 11.8 ms | 12.2 ms | 12.0 ms |
| `png` of the login frame at 2x | 43.6 ms | 43.0 ms | 41.2 ms |

Script: `node tools/wasm-smoke/run.mjs --wasm m2.wasm`, all 14 checks pass in each run. For comparison,
the default features (every font and photo embedded) gave 10,296,801 B before the kit landed. A build with
`opt-level = "s"` for the wasm crate alone came out larger (5,435,354 B) and slower (render tree 12.2 ms), so
it was dropped.

**Editor against the core, every kind of node** (`oracle/editor_vs_core.mjs --scale 1`, same box): fixtures
`tests/render-tree/features.up` (ellipse, polygon, star, path, line, radial and stacked fills, dashed, one-side
and outside strokes, drop and inner shadows, layer and background blur, rotation, opacity, multiply, spans
with bold, italic and underline; area, line, bar, donut and spark charts) and `tests/render-tree/kit.up`
(library photos fetched at run time, procedural art, Lucide and Phosphor icons, an image fill), the 7
`oracle/cases`, 4 clean corpus screens and the tuning dashboard: 15 screens, on average 0.186% of pixels
differ by more than 10% (worst 0.853%, `06-fonts`, which loads all eleven families lazily), mean absolute
difference 0.131%. Before the editor read stroke caps and used the CSS sigma for layer blur, the shapes
screen differed on 0.28%; before art was drawn at the node's size, the kit screen differed on 8.8%.

Phosphor pack loaded at run time (22.12, same box and toolchain, `tools/build-wasm.sh` then `gzip -9`):
4,594,339 B raw, 1,822,265 B gzip -9, with export, checks and the icon, image and kit lists in the build (the
pack alone is 818,686 B). Three `tools/wasm-smoke/run.mjs` runs: load 48.4 to 49.4 ms, login render tree 0.7 to
0.8 ms, 689 node tree 11.0 to 11.1 ms, `png` of the login frame at 2x about 44 ms; all 14 checks pass.

After export landed in main the same build is 5,356,376 B (2,623,543 B gzip -9). With free frames, grids,
constraints and rotation (`tests/render-tree/layout.up`) and the round 1 atlas dashboard (a `free` chart frame,
1440 x 1136, Geist loaded at run time) added to the comparison: 17 screens, mean 0.176%, worst 0.853%
(`06-fonts`), layout fixture 0.058%, atlas 0.144%.

### Fixes round 3 (2026-12-23)

Linux build box, headless Chromium, release builds.

**Kit screens in the browser** (`oracle/editor_vs_core.mjs --scale 1|2 --ref REF kit/showcase/*.up`, `REF` holding
`underpaint render` PNGs): the share of pixels where `up_render_png` differs from the CLI by more than 10 % was
6.3 to 99.3 % per screen at 1x and 6.1 to 99.5 % at 2x before the wasm merged the built-in kit, and 0 % on all
ten screens at both scales after (largest channel difference 1 of 255).

**wasm size** (`tools/build-wasm.sh` with binaryen 134, then `wc -c` and `gzip -9 -c | wc -c`): 4,560,847 B raw,
1,952,081 B gzip -9 on the box (4,561,571 B and 1,946,954 B on the Mac with Homebrew binaryen), from
5,113,708 B raw and 1,978,147 B gzip -9 without `wasm-opt`. `opt-level` stays 3.

**Decorations** (`oracle/pixel_effects.mjs text-decoration`): underline and strike rows are the same pixel rows as
Chromium's at 12, 14, 20, 28 and 40 px; the case differs on 15.15 % of pixels (over 8) before and 11.17 % after,
the rest being glyph anti-aliasing (the same text without decorations differs on 12.02 %). The HTML export of
`tests/export-cases/02-text.up` (`oracle/pixeldiff.mjs --targets html`) went from 1.19 % to 1.14 % at 1x and from
0.64 % to 0.59 % at 2x, largest difference from 185 to 62 and 99.

**Fading gradients** (`#FF0000` to `#0000FF00`, linear and radial): the core PNG and SVG already matched CSS
(0.00 % over 8, `pixel_effects.mjs fade-to-blue`). The editor canvas did not: on `tests/render-tree/fade.up` it
differed from the core on 46.8 % of pixels by more than 10 % and 0 % after the render tree carried
premultiplied stops.

## 13. Core modules and how to add a prop

- `ast.rs`: the Doc (AST v2), the parser (`parse_all` returns the Doc and every error, sorted by line; `parse`
  is `parse_all` that fails with the first error; `parse_nodes`), the canonical printer (`print_doc`,
  `relines` re-numbers `line` after edits), and the JSON form (`doc_to_json`, `doc_from_json`, `node_to_json`).
  Comments: whole-line comments are kept in `comments` of the next node, token, style, `when` line, block or
  page; comments after the last line are `Doc.tail`; a comment at the end of a line is `trailing`.
- `doc.rs`: ids (`locate`, `node`, `parent_id`, `frame_of`), paths (`path_of`, `resolve_path`), frame placement
  (`frame_positions`, `device_size`), `replace_from`, and `Session` (undo, redo, merge, the id high-water mark).
- `ops.rs`: `apply(doc, ops)`; `Session::apply` runs it on a copy and commits only on success.
- `brand.rs`: colour roles and modes. OKLab/OKLCH conversion with gamut mapping, `PAIRS` (section 11), `moved`
  (the light-to-dark move) and `fit` (the contrast fit), `derive_missing` (called by `model::merge_docs`),
  `pair_issues` (the `token-contrast` check, wrapped by `checks/tokens.rs`), and the `token` and `theme` ops
  (section 8), which read the document merged with the built-in kit through `expand_kit`.
- `model.rs`: resolve. `resolve_frames(doc, frames, mode)` runs, per frame: `expand` (instances: parameter
  defaults, instance parameters with variant checks, matching `when` blocks, `{...}` expressions, root props,
  `layer.prop` overrides, slots), `apply_styles` (bundles spliced before the node's own props), `subst_tree`
  (tokens in the mode in force at each node, `mode=` switches it for a subtree; a prop with an unknown token is
  dropped after its error), then `Ctx::apply` turns each prop into typed `El` fields. `expand_frame` returns
  the expanded node tree for one frame (for tools that want the resolved source). `El.id` is the AST id; layers that came from
  a component have `El.inner = true` and the outer instance's id (layout derives `SNode.sub` from that).
- `layout.rs`: taffy layout to a `Scene`; decoded images are cached by content hash (`load_image_cached`).
  Stacks and grids are CSS grids, rows and cols flexboxes, and every child of a free frame is absolute. After
  the first pass, free frames without a size take their children's extent, then constraints run: each child
  with `ch`/`cv` other than left/top gets its inset and size from its written `x`, `w` (or `y`, `h`), the
  parent's written size (`El::design_w`, `design_h`, or the children's extent) and the parent's laid-out size,
  and the tree is laid out again until nothing moves (at most six passes; one when no frame changed size).
  `layout_at_width(screen, ctx, w)` lays a screen out at another width with its written width kept as the
  reference, which is what the responsive check and constraints need.
- `rtree.rs`: `frame_scenes` (resolve and lay out the frames of a page), `render_tree`, `glyph_path`,
  font keys (`inter@wght=600,opsz=20`).
- `hints.rs`: did-you-mean. `unknown_prop` (CSS habits such as `border-radius`, `box-shadow`, `margin`,
  `display`, `justify-content`, camelCase spellings of known props, then edit distance over `PROPS`),
  `kind_hint` (`button`, `input`, `circle`, `colum`, ...), `did_you_mean(name, candidates, prefix)` used for
  tokens, styles, components, parameters, variant values, layers and modes. Numbers accept `px`, `pt`, `dp`
  and `sp` (all pixels); `pad=16px 24px` and `padding="16px 24px"` work like `pad=16,24`.
- `lib.rs`: `Engine::parse_all(src, base)` returns the loaded Doc and every error, `use` failures included at
  the `use` line; `Engine::parse` keeps failing with the first.

Adding a prop (render, kit, checks agents): add the field to `El` in `model.rs` with its default in `El::new`,
then one arm in `Ctx::apply` (`"myprop" => e.myprop = parse_x(v)?`); an `Err(String)` becomes a `syntax`
defect on that line. A key without an arm is reported as an unknown property, so there is no separate list of
known keys; add the key to `hints::PROPS` so a typo of it gets a suggestion. Then read the field where it is drawn (`render.rs`) and emit it in `rtree.rs` (`emit_scene`). New
node kinds go in `kind_of`.

## 14. Render: fonts, text, paint and effects

Files: `fonts.rs` (registry), `text.rs` (shaping, line breaking, placement), `paint.rs` (paints, gradients,
blend modes), `effects.rs` (blurs and shadows), `shapes.rs` (every vector outline), `chart.rs`, `render.rs`
(PNG), `svg.rs` (SVG). The PNG, the SVG and the render tree read the same functions, so they cannot drift.

**Fonts.** `assets/fonts/manifest.json` lists every family, face file, weight range and axis. `FontRegistry`
loads it; Inter is always compiled in, the other families only with the default `embed-fonts` cargo feature
(the wasm build turns it off and adds faces at run time with `up_font_add`, which matches a file to its
manifest face or registers a new family). Selection is the CSS algorithm: family, then style (italic, falling
back to a synthetic 14 degree slant), then the CSS weight rules; a request of 600 or more on a face without
bold is emboldened (outline stroked with width em/24, advances kept, as Skia does). The optical size axis
follows the font size (`font-optical-sizing: auto`). Characters a face lacks fall back to Inter, then Noto
Sans Symbols 2. A font key names one instance: `<face>@wght=600,opsz=20`, where `<face>` is the family slug
plus `-italic` for an italic face, axes are omitted for static faces, and `synb=1` / `syni=1` mark synthetic
bold and italic (`instrument-serif-italic@synb=1`). `glyph_path(key, gid)` gives the outline for a 1 px em.

**Text.** A text node's own content and its `span` children become styled runs that are shaped together
(rustybuzz, with the neighbouring text as context) and broken together with UAX 14. Each run is split by font
fallback before shaping. Letter spacing turns off ligatures as Chrome does. Line boxes follow Blink: ascent
and descent rounded separately, half-leading floored, and the line box is the union of the root strut and each
run's inline box at the fixed line height, so a larger span grows its line the way it does in a browser.
`TextLayout::place` gives absolute glyph origins per run and the decoration rectangles; the PNG, SVG and render
tree all draw from it.
Underline and strike follow Blink's `auto` geometry, not the font's metrics (measured at 31 sizes from 8 to 96 px
in headless Chromium): with `t = max(size / 10, 1)`, thickness is `floor(t)`, the underline top is
`max(1, ceil(t / 2))` below the baseline, and the strike top is `ascent / 3 + t / 2` above it, `ascent` being
the rounded font ascent. Skip-ink is not drawn.

**Paint order** for one node: drop shadows, background blur, fills from last to first (the first fill is on
top), inner shadows, own content (image, text, shape paths, chart), children (clipped to the rounded box when
`clip=true`), stroke. Opacity below 1, a blend mode or a layer blur draw the node and its subtree into a layer
first, which is blurred, then composited with the node's opacity and blend mode. Rotation is a transform on
the node and its subtree around the box centre.

**CSS semantics.** Gradients use the CSS gradient line (length `|w sin a| + |h cos a|`), CSS stop fix-up and
premultiplied interpolation; radial is a circle to the farthest corner. Canvas 2D interpolates gradient
stops without premultiplying, so the render tree carries `premul_stops` output (extra stops between stops of
different alpha) and the editor draws them as they are. Shadow blur is the CSS blur radius
(sigma = blur / 2), spread follows the CSS corner formula, and a frame's shadow is cut out of its box. Blurs are
three box passes sized as the SVG and Skia triple box (sigma 2 or more) or an exact Gaussian kernel below
that. `blur` is `filter: blur()` and `bgblur` is `backdrop-filter: blur()` with mirrored edges. Contained
images are snapped to whole device pixels as Chrome snaps background images.

**Adding an effect.** Add the field to `El` and its arm in `model.rs`; draw it in `Painter::paint_node`
(`render.rs`) at its place in the paint order, with any pixel work in `effects.rs`; write the SVG equivalent in
`svg.rs` (a filter or a clip); emit it in `rtree.rs`; then add a case with hand-written CSS to
`oracle/pixel_effects.mjs` and run it. A new effect is done when its Chromium difference is at edge level.

**Oracles.** `oracle/compare.mjs` checks layout boxes against Chromium with the HTML export (cases in
`oracle/cases`, one per bundled family and one for spans). `oracle/pixel_effects.mjs` renders each effect case
with the core and with hand-written CSS in headless Chromium and also opens the core's SVG in Chromium; it
writes side-by-sides (core, Chromium, difference x4) to `oracle/out/effects/` and prints the share of pixels
whose largest channel differs by more than 8 and by more than 32.
