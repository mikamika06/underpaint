# Underpaint editor UI

The editor chrome (top bar, toolbar, panels, menus, dialogs) is a quiet instrument around the canvas. The bar is
Figma UI3 and Linear: dense, calm, exact, every pixel on purpose. The document is the colourful thing on screen;
the chrome is neutral and gets out of the way.

Code: `src/theme` (tokens and base CSS), `src/ui` (controls), `src/panels` (panels, top bar, toolbar, dialogs).
All colours, sizes and timings below exist as CSS custom properties in `src/theme/tokens.css`; components use
the properties, never raw values.

## 1. Grid and layout

- 4 px grid. Spacing steps: 2, 4, 6, 8, 12, 16, 20, 24, 32.
- Shell (desktop, 1024 px and wider):

```
┌──────────────────────────── top bar 44 ─────────────────────────────┐
│ left 248      │                canvas                 │  right 272  │
│ pages         │                                       │  design     │
│ layers        │                                       │  code       │
│ assets        │           [ floating toolbar ]        │  checks     │
└───────────────┴───────────────────────────────────────┴─────────────┘
```

- Panels are attached to the window edges and separated from the canvas by a 1 px `--line`. Panel bodies
  scroll on their own; headers stay.
- Panel padding: 12 px left and right. Section: 36 px header (title left, actions right), rows of 32 px
  holding 24 px controls, 8 px between controls in a row, 12 px under the last row, 1 px `--line` between
  sections.
- Floating toolbar: a 40 px pill centred 16 px above the bottom of the canvas, 32 px tool buttons.
- 768 to 1023 px: the right panel collapses to a toggle in the top bar and opens over the canvas.
- Under 768 px (phones): a viewer. Top bar 48 px with the mark, file name (truncated) and the page, the GitHub
  star and a menu; no side panels; canvas pans and zooms with touch; layers and checks open as a bottom sheet.
  Nothing overflows horizontally at 360 px.

## 2. Type

Inter (variable, `assets/fonts/InterVariable.ttf`, served with the editor), `font-optical-sizing: auto`,
tabular numbers in every numeric field. Light text on dark is drawn 30 units lighter so both themes read at
the same weight.

| role | size / line | weight light / dark | use |
|---|---|---|---|
| caption | 11 / 14 | 450 / 420 | field labels (X, W), kbd hints, counts, badges |
| body | 12 / 16 | 450 / 420 | everything by default |
| strong | 12 / 16 | 600 / 570 | section titles, selected tab, menu headings |
| title | 13 / 18 | 600 / 570 | file name, dialog section titles |
| heading | 15 / 20 | 600 / 580 | dialog titles, palette input |
| display | 22 / 28 | 650 / 620 | empty state and gallery title |
| mono | 11.5 / 18 | 450 | code panel (`JetBrains Mono`, then the system mono) |

Sentence case everywhere. No trailing periods on labels. Units are implied (px); opacity shows `%`.

## 3. Colour

Neutrals use alpha over the panel colour, so hover and field fills work on every surface.

| token | light | dark | use |
|---|---|---|---|
| `--bg` | white | `#1C1C1F` | panels, top bar |
| `--bg-raised` | white | `#26262A` | popovers, menus, dialogs, toolbar |
| `--bg-sunken` | `#F5F5F6` | `#161618` | code blocks, previews |
| `--canvas` | `#F0F0F2` | `#131315` | canvas when the page sets no `bg` |
| `--fill-1` | ink 4.5 % | white 6 % | hover, fields |
| `--fill-2` | ink 8 % | white 10 % | pressed, active segment track |
| `--fill-3` | ink 12 % | white 14 % | strong hover in fields |
| `--line` | ink 8 % | white 7.5 % | dividers |
| `--line-strong` | ink 14 % | white 13 % | field borders on hover, swatch rings |
| `--ink` | `#17171A` | `#EDEDF0` | text, icons |
| `--ink-2` | `#5E5E68` | `#A5A5AE` | secondary text, idle icons |
| `--ink-3` | `#8F8F99` | `#73737C` | placeholders, labels, kbd |
| `--ink-4` | `#BDBDC4` | `#4B4B52` | disabled |
| `--accent` | `#1A73FF` | `#3D8BFF` | selection, focus, primary buttons, on toggles |
| `--accent-soft` | accent 11 % | accent 20 % | selected rows, on toggles |
| `--accent-ink` | `#0B5FD9` | `#8AB8FF` | accent text on soft fills |
| `--component` | `#8A4DFF` | `#A983FF` | components, instances, their layer rows |
| `--danger` | `#E5484D` | `#FF6369` | errors |
| `--warning` | `#E38F00` | `#FFB224` | warnings |
| `--success` | `#2A9D5F` | `#3DD68C` | passing checks, saved |
| `--brand` | `#FF5A1F` to `#FF9F43` | same | the mark only |

The canvas selection colour is `--accent` and the component colour `--component`; the canvas reads them with
`getComputedStyle` so both sides of the editor agree.

## 4. Shape, depth, motion

- Radii: 4 (checkbox, swatch, kbd), 6 (fields, buttons, rows), 8 (cards, tiles), 12 (popovers, menus, toasts,
  dialogs), full (toolbar, toggles, avatars).
- Depth: panels are flat. Popovers and menus: 1 px hairline plus a soft two-layer shadow (`--shadow-pop`).
  Dialogs: `--shadow-dialog` over a 40 % scrim with a 2 px backdrop blur.
- Motion: hover colours change instantly. Popovers and menus scale from 0.97 and fade in 140 ms with
  `--ease-out` (`cubic-bezier(.16,1,.3,1)`) from the side of their anchor, and leave in 90 ms. Toasts rise 8 px
  in 220 ms. Tree rows expanding do not animate (instant reads faster). `prefers-reduced-motion` turns every
  transition off.

## 5. Icons

Lucide (ISC), copied verbatim from `lucide-static` 1.95.0 into `src/ui/icons.ts` by `tools/ui_icons.py`. Drawn
inline as SVG at 16 px with stroke 1.75 (about 1.2 px), `currentColor`, round caps and joins. 14 px inside
24 px fields, 16 px in 24 to 32 px buttons. The GitHub mark is Octicons `mark-github` (MIT).

Layer kinds: screen `frame`, row `columns-3`, col `rows-3`, stack `layers-2`, grid `layout-grid`, free
`square-dashed`, rect `square`, ellipse `circle`, line `minus`, polygon `hexagon`, star `star`, path `spline`,
text `type`, image `image`, icon `smile`, chart `chart-column`, divider `separator-horizontal`, spacer
`move-horizontal`, slot `square-dashed-bottom`, component `component` (purple), instance `diamond` (purple).

## 6. Controls

- **Buttons**: 24 px (panels) or 28 px (top bar, dialogs). Variants: ghost (default, icon only or icon and
  label), secondary (`--fill-1`), primary (`--accent`, white text). Icon buttons are square.
- **Fields**: 24 px, `--fill-1`, radius 6, no border until hover (`--line-strong`) or focus (1 px `--accent`).
  A leading label or icon (11 px, `--ink-3`) is a scrub handle: drag left and right to change the value
  (1 per 2 px, Shift x10, Alt x0.1), `ew-resize` cursor. Typing accepts arithmetic (`24*2`, `+8`, `/2`, `50%`
  of the current value), Enter commits, Escape restores, arrows step 1 (Shift 10). A field in a multi-selection
  with different values shows `Mixed`.
- **Colour picker**: 240 px popover. Tabs Custom / Tokens; HSV square 216 x 168, hue and alpha sliders 12 px
  high with round 14 px thumbs, eyedropper button where `window.EyeDropper` exists, hex and alpha fields,
  document colours and token swatches (20 px, radius 4) under a divider. Solid / linear / radial / image paint
  types in a segmented control on top; gradients add the stop editor: a 20 px bar with the gradient over a
  checkerboard, stops as 14 px rounded handles, click the bar to add a stop, drag to move, drag off or Delete to
  remove, and an angle field.
- **Select and combobox**: 24 px trigger with a chevron; the list is a menu with a search field when there are
  more than 8 items; arrows move, Enter picks, type to filter.
- **Segmented control**: `--fill-1` track, the active segment raised (`--bg-raised` and a hairline shadow), icon
  or text segments, 24 px.
- **Toggle**: 28 x 16 switch, accent when on. **Checkbox**: 14 px, radius 4.
- **Tree**: 28 px rows, indent 12 px per level, chevron, kind icon, name, hover actions (hide, lock) on the
  right. Selected rows `--accent-soft`; children of a selected row a lighter `--accent-soft` at 50 %. Drag to
  reorder: a 2 px accent line with a 6 px circle at its start for before and after, a 1 px accent outline for
  inside.
- **Tooltip**: after 500 ms (instant when another tooltip was open in the last 800 ms), 24 px, `--ink` fill
  with inverted text, shortcut in a lighter tone, radius 6.
- **Menus and context menus**: 28 px items, 4 px inset, radius 6 hover, shortcut right-aligned in `--ink-3`,
  separators with 4 px margins, submenus open on hover after 120 ms.
- **Toast**: bottom centre above the toolbar, `--bg-raised`, icon, message, optional action, 4 s.
- **Command palette** (Cmd+K): 560 px wide, 15 px input, results grouped (Actions, Layers, Pages), each with
  icon, label, context (layer path) and shortcut; fuzzy match with matched letters in `--ink` and the rest in
  `--ink-2`.

## 7. States

| state | look |
|---|---|
| hover | `--fill-1` behind rows and ghost buttons; `--line-strong` border on fields |
| pressed | `--fill-2` |
| selected | `--accent-soft` fill, `--accent-ink` icon (toggles); raised segment (segmented) |
| focus (keyboard) | 2 px ring of `--accent` at 40 %, fields a 1 px `--accent` border |
| disabled | 40 % opacity, no pointer events |
| mixed | the word `Mixed` in `--ink-3` |
| bound to a token | a chip: swatch or `$` glyph, token name, on `--fill-2`; click opens the token list, the unlink icon detaches |
| component | `--component` for icons and names of components and instances |
| error, warning | `--danger`, `--warning` icons; soft fills of the same at 12 % behind rows |

## 8. Panels

- **Left**: tabs Layers / Assets at the top; pages list (collapsible, 28 px rows) above the layer tree.
- **Right**: tabs Design / Code / Checks. Design is sections in this order: selection header (kind icon,
  name, component badge), frame (device presets), position and size (X, Y, W, H with fill / hug / fixed,
  rotation), auto layout (direction, 3 x 3 alignment, gap, padding, wrap, clip), grid, constraints, layer
  (opacity, blend), fill, stroke, effects, text (font picker previewing each family, weight, size, line height,
  tracking, alignment, decoration, case), instance (variant dropdowns, parameters). Empty selection shows the
  page: background, tokens and modes.
- **Code**: target segmented (HTML, React, SwiftUI), file tabs, highlighted code on `--bg-sunken`, copy.
- **Checks**: summary (errors, warnings), groups by severity, rows with check name, message, path; click zooms
  the canvas to the defect, a Fix button applies the defect's `fix` when it is a prop change.

## 9. Top bar

Left: the mark, file name (rename on double click), page switcher. Centre: nothing (the canvas is the centre).
Right: theme mode switch for the document tokens (light / dark), zoom menu, checks badge, Run code (served
mode), Export, GitHub star. The editor's own chrome theme follows the system and can be pinned in the main menu.

## 10. How the panels talk to the core

- Every edit goes through `store.apply(ops)` with the ops in `src/state/types.ts`; the panels never write text.
  Fields write on Enter or blur; drags and colour pickers pass a `merge` key so one gesture is one undo step.
- The core has no op that changes a node's kind. Switching auto layout direction on a `row`, `col` or `stack`
  deletes the node and inserts its own source with the new kind at the same index (`rebuildOps` in
  `design/Layout.tsx`); screens and frames take `dir=` instead. Removing auto layout turns the node into a
  `stack` and pins each child with `pos=abs x y w h`.
- `RNode.parent` is an index into the render tree, not a node id: panels find parents with `store.parentOf`.
- Checks run per screen (`doc.check(frame)`), 250 ms after the last edit; defect ids are prefixed with the screen
  id because each screen numbers its defects from D1. Fix parses `key=value` pairs from the defect's `fix` text
  and drops the alternatives written as `(or ...)`.
- Component tiles in Assets are drawn by the core: a scratch document holds the current text plus one backdrop
  frame per variant, each frame is rendered to PNG, and identical PNGs are merged into one tile.
- The icon browser lists only the editor's Lucide names that the loaded core draws (a scratch document with every
  name, `shape.missing` filtered out), so an icon picked there never renders as a box.
- Code shows the selection's `.up` source from the document JSON; HTML, React and SwiftUI come from
  `doc.exportCode` when the core has it. Export writes through `POST /api/export` in served mode and downloads
  files (a zip for several) in the web build.
- Tests: `test/ui/panels.mjs` edits through the panels and asserts the document text, and checks that the wallet
  demo and the bundled demos have no syntax defects and no missing icons; `test/ui/shoot-app.mjs` takes the
  screenshots (desktop, 900 px, 390 px phone, light and dark).
