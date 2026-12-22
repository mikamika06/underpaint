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
- **Paths** are the agent-facing address: `Screen/layer/layer` by names (version 1). Nodes without a name are
  addressed by `kind#index` among their siblings (`Home/list/row#2`).
- **Ops** (JSON) change a Doc. Each op addresses a node by `id` or by `path`:

```json
{"op":"set","id":12,"props":{"fill":"#FF5A5F","w":"fill"}}       // null removes a prop
{"op":"text","id":12,"value":"New label"}
{"op":"rename","id":12,"name":"title"}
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

- **Undo and redo** are snapshot based: before each op batch the core keeps a copy of the Doc (ids included);
  batches with the same `merge` key in a row (one drag) make one step. 200 steps are kept. An external change
  (the agent rewrote the file) is one more step, so a human can undo an agent's edit.
- **Reload with stable ids.** `Doc::replace_from(text)` parses the new text and gives each new node the id of
  the old node with the same path and kind, so the editor keeps its selection and knows which nodes are new
  (it animates them in).

## 4. Render tree (core to editor)

`render_tree(page_id, mode)` returns everything the editor needs to draw a page and hit-test it, with all
values resolved:

```json
{
  "page": 1, "bg": "#E9E9EC",
  "frames": [3, 40],
  "nodes": [
    {
      "id": 3, "sub": null, "parent": null, "path": "Home", "kind": "screen", "name": "Home",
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
  "fonts": ["inter@wght=600,opsz=20"]
}
```

- `m` is the absolute affine transform `[a,b,c,d,e,f]` from the node's local box `(0..w, 0..h)` to page
  coordinates; `bbox` is the axis-aligned bounds of the transformed box.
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
  (`/api/asset?src=`) or from the core (`lib:` and `art:` sources).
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
| `up_doc_open(text) -> handle` | `.up` or JSON text | `{"ok":true,"pages":[{"id":1,"name":".."}],"errors":[...]}` |
| `up_doc_apply(h, ops_json)` | ops, optional `merge` | `{"ok":true,"changed":[ids],"errors":[]}` |
| `up_doc_undo(h)`, `up_doc_redo(h)` | | `{"ok":true,"can_undo":..,"can_redo":..}` |
| `up_doc_replace(h, text)` | external change | `{"ok":true,"new":[ids],"removed":[ids]}` |
| `up_doc_text(h)` | | canonical text |
| `up_doc_node(h, id, sub)` | | the AST node with its props, resolved values and computed box |
| `up_render_tree(h, page, mode)` | | render tree JSON (section 4) |
| `up_glyph_path(font, gid)` | | SVG path string |
| `up_render_png(h, node, scale)` | | PNG bytes (thumbnails, export) |
| `up_check(h, node)` | | the check report JSON |
| `up_export(h, node, target)` | `html`, `react`, `swiftui`, `css`, `tailwind` | `{"files":[{"path":..,"text":..}]}` |
| `up_kit_list()`, `up_icons(query)` | | lists for the assets panel |
| `up_import_figma(json)` | Figma REST file JSON | `{"text": "..."}` |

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

## 7. Live server and native window

`underpaint open FILE|DIR` (and the MCP `canvas` tool) start one local server per directory on 127.0.0.1:

| route | |
|---|---|
| `GET /` | the editor (embedded `editor/dist`) |
| `GET /api/files` | the `.up` files in the directory |
| `GET /api/file?path=` / `PUT /api/file?path=` | read / write a document (writes are atomic) |
| `GET /api/events` | server-sent events: `{"type":"changed","path":..,"text":..,"by":"agent"|"editor"}` |
| `GET /api/asset?src=` | images, fonts and library files |
| `POST /api/export?path=&node=&target=` | write an export to `export/<screen>/` and return the file list |

The server polls file modification times every 150 ms, so any writer (the MCP server, an editor, `vim`) shows up
live. The native window (`--window`, default on macOS and Windows) is a `wry` webview on the same URL; on Linux
and with `--browser` it opens the default browser.

## 8. Agent interface

CLI (all commands take `--json` where it makes sense):

```
underpaint render FILE [--screen S] [-o out.png|out.svg] [--scale 2] [--overlay] [--width 375]
underpaint check  FILE [--screen S] [--json] [--only a,b] [--png overlay.png]
underpaint export FILE --screen S --to html|react|swiftui [-o DIR]
underpaint open   FILE|DIR [--browser] [--port N]
underpaint patch  FILE OPS.json      underpaint fmt FILE      underpaint diff A B
underpaint import figma FILE.json [-o out.up]
underpaint kit | icons [Q] | images [Q] | fonts | guide [topic] | mcp | bench FILE
```

MCP tools (stdio): `guide(topic)`, `kit()`, `write(path, text)`, `read(path)`, `patch(path, ops)`,
`render(path, screen, scale, overlay)` (returns the PNG as an image and the defect summary), `check`,
`defect(path, id)` (zoomed crop), `export(path, screen, target)` (returns files and a screenshot of the running
code when a browser is available), `canvas(path)` (opens the live editor and returns its URL), `icons(query)`,
`images(query)`, `import_figma(path)`.

## 9. Code export

- **HTML/CSS**: flexbox and grid matching the layout, CSS custom properties for tokens (one class per mode),
  `@font-face` for the bundled fonts used, inline SVG for icons, shapes and charts, images copied next to the page.
- **React + Tailwind**: a runnable Vite project (`package.json`, `index.html`, `src/main.tsx`,
  `src/screens/*.tsx`, `src/components/*.tsx`, `src/index.css` with `@import "tailwindcss"` and `@theme`
  tokens). Components become React components; variants become props. Exact sizes use arbitrary values
  (`w-[343px]`); token values use the theme names (`bg-surface`, `text-ink`, `rounded-lg`).
- **SwiftUI**: one view per screen, `VStack`/`HStack`/`ZStack`/`Grid`, fonts and colours from an asset
  extension.
- **Pixel check**: `oracle/pixeldiff.mjs` renders each gallery screen with the core, screenshots the exported
  HTML and the built React app in Playwright Chromium at the same size and scale, and reports the share of
  pixels that differ by more than 10 % (per channel) and the mean difference.

## 10. Checks

Version 1 checks stay (overflow, clipped, truncated, overlap, contrast, touch-target, off-grid, spacing,
outside, alt-text, missing-image, syntax). The checker lives in `crates/core/src/checks/`, one module per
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
| `hierarchy` | the main heading (a uniquely placed text named title/heading/headline/hero/h1-h3, not inside a control) under 1.2x the body size and not bolder by 200; more than 6 font sizes on a screen | a size of 1.2x body or more, the sizes to merge |
| `palette` | a colour written on one line only, not a token, within ΔE2000 5 of a chromatic token colour or 1.5 of a neutral one (without colour tokens: of a colour used on 3 or more lines, ΔE 3) | the token or colour to use |
| `measure` | a wrapped paragraph (24 px or smaller, 2 or more lines) averaging more than 80 characters per line, or under 20 over 3 or more lines | a `w=` or `maxw=` giving about 66 or 45 characters |
| `safe-area` | text, icons, controls or non-background images inside the status bar or home-indicator area of a fixed-height phone screen, 4 px deep or more. Insets: 54/34 for 393x852, 402x874, 430x932, 440x956; 47/34 for 390x844, 375x812, 360x780, 428x926; 20/0 for 375x667, 320x568, 414x736; 24/16 for common Android sizes. A drawn status bar (a frame named `status*`, or a time like "9:41" in the band) counts as chrome | `pt=`/`pb=` on the frame that owns the padding, or a status bar row |
| `balance` | on a fixed-height screen at least 400 px tall, an empty vertical band over half the height (the content is bunched at one end) | spread the sections, anchor the actions at the bottom, or `h=hug` for a scrolling page |

Not flagged on purpose: a single sibling card that is at least 120x120 and the only one with a different fill,
stroke or shadow (a highlighted plan) is left out of `spacing` and `rhythm` comparisons; two buttons that differ
only in colour (primary and secondary) are not a defect; `align` stays quiet on nodes `spacing` already
reported. Font families (more than 3 per screen) wait for the model to carry a family per text.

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
`tests/corpus-real` (screens agents produced in the mockline critique runs). `tools/eval.py FOLDER` scores a
folder against its `// expect: check path` lines.

## 11. Built-in kit

`use "underpaint:kit"` gives tokens (colour roles in light and dark: `bg`, `surface`, `surface2`, `ink`,
`muted`, `subtle`, `line`, `accent`, `onAccent`, `success`, `warning`, `danger`, plus palettes), a type scale,
spacing `space.1..space.16`, radii, shadows `shadow.1..shadow.4`, and components with variants (Button,
IconButton, Input, Search, Select, Checkbox, Switch, Radio, Segmented, Tabs, Chip, Badge, Avatar, AvatarGroup,
Card, ListRow, NavBar, TabBar, Sidebar items, Table rows, Stat, Progress, Slider, Toast, Sheet, EmptyState).
Themes switch the whole kit: `use "underpaint:kit/graphite"` and others listed by `underpaint kit`.
`underpaint guide patterns` documents screen recipes; `underpaint guide taste` gives the taste rules the
gallery was judged by.

## 12. Measurements

Every number in the README comes from a script in `oracle/` or `tools/`, with the machine named. This section
records each method and result as they are made.
