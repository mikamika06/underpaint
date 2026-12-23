# The `.up` format, version 2 (contract)

This is the reference every part of Underpaint builds against: the parser and printer, the editor, the
exporters, the checker, the built-in kit and the agent guide. It extends the version 1 format (the
`tests/corpus-*` screens must keep parsing and keep their meaning). The agent guide (`AGENTS.md`, printed by
`underpaint guide`) is a shorter teaching version of this file.

A document is a text file. Indentation is two spaces. `//` starts a comment. A line is

```
kind [name] ["content"] key=value key="value with spaces" ...
```

Values never contain spaces unless quoted (spaces inside `{...}` expressions are fine). Numbers are pixels; a
`px`, `pt`, `dp` or `sp` suffix is accepted and ignored. Lists inside a value use `,`; several paints or effects in one
value are separated by `;`.

## 1. Top-level blocks

```
use "kit.up"                       // import tokens, styles and components (path relative to this file)
use "underpaint:kit"               // the built-in kit (section 9)

tokens modes=light,dark            // modes are optional; without them each token has one value
  bg        #FFFFFF  #0B0B0C       // one value per mode, in the order of modes=
  ink       #0B0B0C  #F4F4F5
  accent    #5B5BD6               // one value: same in every mode (derived per mode over a kit, see below)
  space.4   16                     // numbers
  radius.lg 16
  h1        32/40/700              // type shorthand size/line-height/weight (version 1)

styles                             // named prop bundles; applied with style=name or style=a,b
  title  font="Instrument Serif" size=40 lh=44 tracking=-0.8
  card   fill=$surface radius=20 pad=20 shadow=$shadow.2
  label  size=13 weight=500 color=$muted case=upper tracking=0.6

component Button label="Button" variant=primary|secondary|ghost size=md|sm|lg icon=none
  row root h=44 px=18 gap=8 radius=12 fill=$accent align=center justify=center role=button
    icon lead "{icon}" size=18 color=$onAccent visible={icon!=none}
    text label "{label}" size=15 weight=600 color=$onAccent
  when variant=secondary
    root.fill=$surface2 label.color=$ink lead.color=$ink
  when variant=ghost
    root.fill=transparent label.color=$accent
  when size=sm
    root.h=32 root.px=12 label.size=13

page "Mobile" bg=#E9E9EC
  screen Home w=393 h=852 x=0 y=0 fill=$bg
    ...
  screen Settings w=393 h=852 x=473 y=0
    ...
```

- `screen` blocks written outside any `page` belong to a page named `Page 1` (version 1 files).
- Top-level frames on a page have canvas coordinates `x`, `y`. When missing, a frame goes 80 px right of the
  previous frame's right edge at the previous frame's `y` (the first at 0, 0); the width comes from `w`, `size`
  or `device` (390 when none is a number). On a page with two or more top-level frames the printer writes the
  computed values back; a lone frame keeps none. `x`/`y` on a top-level frame never affect its layout.
- `page "Mobile"` or `page Mobile`; a page without a name is `Page N`.
- `tokens` may appear once per file (several blocks are merged); imported files merge (later wins). Without
  `modes=` the whole rest of a token line is its value (version 1, so `linear(180, #FFF, #000)` with spaces
  works); with `modes=` the values are split at spaces outside parentheses and quotes, so quote a value that
  contains spaces.
- A token with fewer values than the modes in force takes its first value in the missing modes, except when an
  imported kit or theme (`use "underpaint:kit/sage"`, or a file with `modes=`) has a value for that name in that
  mode and the token's first value is a literal colour: then the missing value is derived from the kit's own
  light-to-dark move for that token, keeping the author's hue, and fitted to contrast with the colours it is
  paired with (DESIGN.md section 11). So `accent.soft #FCEADF` over a kit gets a dark tint in dark mode. The text
  of the document does not change; render, check, the editor and the export all use the derived value.
- `when` lines hold conditions (keys without a dot); `layer.prop=value` pairs may follow on the same line or on
  the indented lines under it.
- `style=a,b` applies the bundles in order (a later bundle wins over an earlier one for the same key), and the
  node's own props win over every bundle wherever they are written on the line. A bundle may itself hold
  `style=`. `style=$h1` and `style=16/24/700` are version 1 type styles and still work; a bare `style=h1` that
  names no bundle but a type-style token means `style=$h1`; `style=$card` naming a bundle means `style=card`.
- `use font "MyFont.ttf"` adds a font file next to the document (section 10).
- A `$name` reference resolves through tokens; `$a.b` names are plain names with dots.

## 2. Node kinds

| kind | meaning |
|---|---|
| `screen` | a top-level frame (artboard). Needs `w`, `h` (`h=hug` for a scrolling page) or `device=` |
| `frame` | a frame; `layout=col` by default (`row`, `col`, `stack`, `grid`, `none`) |
| `row`, `col`, `stack`, `grid` | shorthands for `frame layout=...` |
| `free` | shorthand for `frame layout=none`: children are placed by `x`, `y` and pinned by constraints |
| `rect`, `ellipse` | shapes |
| `line` | a line from the node's top-left to bottom-right; `w=120 h=0` is horizontal |
| `polygon` | `sides=6` |
| `star` | `points=5 inner=0.45` |
| `path` | `d="M0 0 L24 12 L0 24 Z"`; the path is drawn in a box `vw` x `vh` (default: its bounds) scaled to `w` x `h` |
| `text "..."` | text; `\n` breaks a line; `span` children style parts of it (section 5) |
| `span "..."` | a run inside a text |
| `image "src"` | an image (section 7) |
| `icon "name"` | an icon from a bundled set (section 8) |
| `chart` | a data chart drawn as vectors (section 6) |
| `divider`, `spacer`, `slot` | as in version 1 |
| `Capitalized` | an instance of a component |

`device=` presets for screens: `iphone` 393x852, `iphone-se` 375x667, `iphone-max` 430x932, `android` 412x915,
`ipad` 820x1180, `laptop` 1280x832, `desktop` 1440x1024, `web` 1440 x hug.

## 3. Layout

Everything from version 1 stays: `w`/`h` as a number, `fill` or `hug`; `minw maxw minh maxh`; `aspect=16:9`;
`grow=1`; `gap`, `rowgap`; `pad`, `px`, `py`, `pt pr pb pl`; `align=start|center|end|stretch|baseline`;
`justify=start|center|end|between|around|evenly`; `wrap=true`; `self=`; `pos=abs` with `x y right bottom`;
`clip=true`; negative gap.

New:

- **Grid.** `grid cols=3` (equal columns), `cols=240,1fr,2fr` (px, fractions and `auto`), `rows=` likewise
  (default auto rows), `gap=` or `colgap=` and `rowgap=`. Children: `span=2`, `rowspan=2`, `col=1 row=2`
  (1-based). A fraction column never grows past its share because of its content (CSS `minmax(0, 1fr)`).
  A child hugs its content inside its cell unless it has `w=fill` or `h=fill`, which fill the cell;
  `align=` places children vertically in their cells and `justify=start|center|end` horizontally. Without
  `cols=` a grid has one column. `span`, `rowspan`, `col` or `row` on a child whose parent is not a grid is a
  warning.
- **Free frames.** In `free` (or `layout=none`, `dir=free`) children need `x`, `y`, `w`, `h`; `right=` and
  `bottom=` pin a side instead. A free frame without `w`/`h` hugs its children (their furthest right and bottom
  edges plus its right and bottom padding). Constraints say how a child follows when the frame is resized:
  `ch=left|right|lr|center|scale` (default `left`) and `cv=top|bottom|tb|center|scale` (default `top`). `lr`
  keeps both side distances (stretches), `center` keeps the offset from the middle, `scale` scales position and
  size. The size the coordinates were written for is the frame's own `w`/`h` when it has numbers (a screen's
  written width when the checker lays it out at another width), otherwise the extent of its children; a free
  frame with `w=fill` that comes out wider moves its `ch=right` children to keep their distance from that
  extent's right edge. `pos=abs` children inside auto layout take the same constraints.
- **Rotation.** `rotate=12` (degrees, clockwise, around the centre). Layout uses the unrotated box.
- **Responsive range.** `responsive=320..430` on a screen: the checker lays the screen out again at each end
  of the range and at 375 and reports what breaks. A screen with `w=fill` children is expected to stretch.
- **Variable mode.** `mode=dark` on a screen or any frame picks that mode for the tokens of that node and
  everything inside it (an inner `mode=light` switches back). Without `mode=` the page's mode applies (the
  first mode in `modes=`, or the mode the editor or `render_tree` asks for).
- **Hidden nodes.** `visible=false` (also from an expression such as `visible={icon!=none}` or a `when`
  override) hides a node and it takes no space in auto layout (as in Figma); its icon or image is not looked
  up. `opacity=0` keeps the space. The kit relies on this for optional icons, hints, counts and checkmarks.

## 4. Paint and effects

- **Fills.** `fill=` takes one paint or several separated by `;`, **first on top** (CSS order):
  - colour: `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `$token`, `white`, `black`, `transparent`;
  - `linear(angle, stop, stop, ...)`: angle in degrees, CSS convention (0 = to top, 90 = to right,
    180 = to bottom); a stop is `colour` or `colour pos%`;
  - `radial(stop, stop, ...)` or `radial(at 30% 20%, stop, ...)`: circle from that centre to the farthest corner;
  - `image(src, cover|contain|fill)`: an image as a fill of any frame or shape.
  - Example: `fill=linear(160,#FFFFFF14,#FFFFFF00);#17171A`.
- **Strokes.** `stroke=1,#E4E4E7` or `stroke=2,$accent,outside` (`inside` default, `center`, `outside`);
  `dash=4,4`; `sides=bottom` or `sides=top,bottom` draws only those sides (frames and rects); `cap=butt|round|square`
  and `join=miter|round|bevel` for lines, paths and open shapes. A frame's stroke is drawn on top of its
  children (as in Figma), so content never covers the border. A `line` without a stroke gets `1,#E5E7EB`; a
  `line` without sizes is horizontal in a column and vertical in a row, like `divider`.
- **Radius.** `radius=12`, `radius=12,12,0,0` (tl, tr, br, bl), `radius=full`.
- **Effects.**
  - `shadow=x,y,blur[,spread],colour`; several separated by `;`, first on top; presets `sm`, `md`, `lg`,
    `xl` (`0,24,48,-8,#0F172A33`), and tokens. `blur` is the CSS blur radius (Gaussian sigma = blur / 2) and
    `spread` grows the shape with CSS corner rules, exactly as `box-shadow`. A frame's shadow is cut out of its
    own box; a text, icon or shape node casts the shadow of its drawn pixels (CSS `text-shadow`, `drop-shadow`);
  - `inner=x,y,blur[,spread],colour` inner shadow (CSS `box-shadow: inset`);
  - `blur=8` blurs the node itself and everything in it, as CSS `filter: blur(8px)` (sigma = 8);
    `bgblur=24` blurs what is behind it inside its shape, as CSS `backdrop-filter: blur(24px)` (sigma = 24,
    mirrored edges; frosted glass, needs a translucent fill);
  - `opacity=0.6`; `blend=multiply|screen|overlay|darken|lighten|color-dodge|color-burn|soft-light|hard-light|difference|exclusion|luminosity|color|hue|saturation`.
- `color=` on a frame is inherited by the text and icons inside it (version 1).

## 5. Text

- `font="Inter"` (family; section 10), `size=16`, `weight=100..900|regular|medium|semibold|bold`,
  `italic=true`, `lh=24` (px) or `lh=1.4` (multiple), `tracking=-0.4` (px), `align=left|center|right|justify`,
  `valign=top|center|bottom` (fixed-height text), `case=upper|lower|title`, `underline=true`, `strike=true`,
  `maxlines=2`, `tabular=true` (tabular numbers), `features=ss01,cv11` (OpenType features).
- Sizing: `w=hug` (default) is one line as wide as the content; a number, `fill` or `maxw` wraps; `h` is
  `hug` unless fixed.
- **Spans.** Children of a text style ranges of it. The parent's content comes first, then each span in order:

  ```
  text total "Total " size=15 color=$muted
    span "$1,204.00" weight=600 color=$ink tabular=true
    span " this month"
  ```

  Spans take `font size weight italic color tracking underline strike case features tabular`.

## 6. Charts

`chart` draws data as vector shapes inside its box. It is a real node: it can be sized, filled, exported.

```
chart spend kind=area data="12,18,14,22,19,28,24,31" w=fill h=120 color=$accent fill=linear(180,$accent 30%,#5B5BD600) smooth=true
chart split kind=donut data="42,28,18,12" colors="$accent,$teal,$amber,$rose" w=160 h=160 thickness=18 gap=2
chart weekly kind=bar data="4,7,5,9,6,3,8" w=fill h=96 color=$accent radius=4 barwidth=0.6 highlight=3
```

`kind=line|area|bar|donut|spark` (spark = line without padding). Props: `data`, `min`, `max` (default from the
data, 0 for bars), `color`, `colors`, `fill`, `sw` (line width, default 2), `smooth`, `radius` (bars),
`barwidth` (0..1 of the slot), `highlight` (0-based index drawn in `color`, others at 35 % opacity),
`thickness` and `gap` (donut, gap in degrees), `dots=true` (line points), `grid=3` (horizontal guide lines in
`gridcolor`). Axis labels are ordinary text nodes laid out by the author.
Defaults: `color` #5B5BD6; an `area` without `fill` gets a vertical gradient from `color` at 22 % to
transparent; `radius=4`, `barwidth=0.6`; donut `thickness` 24 % of the radius and `gap=2`; a donut without
`colors` uses `color` at falling opacities; `gridcolor` #71717A at 22 %. Lines are smoothed with a monotone
cubic (no overshoot) unless `smooth=false`. A chart without sizes is `w=fill h=120` (donut 160 x 160).

## 7. Images

- `image "photo.jpg"`: a PNG, JPEG or WebP path relative to the file. Always give `alt` (`alt=""` if decorative).
- `image "lib:portrait-03"`: the built-in image library (`underpaint images [QUERY]` lists or searches it with
  sizes, descriptions and tags): 12 portraits, 10 album covers, 6 products, 6 places, 4 food, 4 textures,
  about 800 px on the long side. Every file was generated for the project and is licensed with it. A missing
  name is a `missing-image` error that names the closest library images.
- `image "art:aura/7"`: procedural artwork drawn by the engine at the node's real size and scale, `name/seed`
  (seed defaults to 1); names: `aura` (soft light pools), `grain` (gradient with film grain), `blobs`, `waves`
  (paper-cut bands), `rings` (contour lines), `grid` (lines for odd seeds, dots for even), `noise` (marble).
  Aliases: `mesh` (aura), `gradient` (grain), `glow` (blobs), `wave`, `ripples`, `dots`, `marble`. Output is deterministic.
- `colors="$bg,$accent,#F5D0FE"` on an art image: **the first colour is the ground, the others are lights**.
  One colour derives a ground and a light from it; without `colors=` each kind has its own palette. Tokens
  resolve per mode. The printer and the render tree carry the colours inside the source as
  `art:aura/7?colors=0B0A24,2E2F94` (hex without `#`); both spellings are accepted on input.
- `fit=cover|contain|fill`; a `hug` side follows the image's aspect ratio (version 1).

## 8. Icons

`icon "name"` with `size=` (default 20), `color=`, `sw=` (stroke width, outline sets only).

- Lucide (ISC), outline: `icon "heart"` or `icon "lucide:heart"`.
- Phosphor (MIT): `icon "ph:heart"` (regular), `ph:heart-fill`, `ph:heart-duotone`, `ph:heart-bold`,
  `ph:heart-light`, `ph:heart-thin`.
- `underpaint icons QUERY` searches names, tags and categories of both sets by meaning and prints
  `name (tags)` lines, best first (`icons bank` gives `ph:bank`, `landmark`, `piggy-bank`).
- Lucide 1.95 has 2,204 icons plus 329 older names kept as aliases (`home` draws `house`); Phosphor 2.1 has
  1,512 icons in each of the six weights.
- An unknown name draws the closest icon by meaning and is a `missing-icon` warning that names what was drawn; when
  nothing is close it is a `missing-icon` error and nothing is drawn. Both list the three closest real names.

## 9. Components and variants

- `component Name param=default ...` has exactly one root node. Parameters:
  - text or value parameters: `label="Button"`, used as `{label}` anywhere in strings or values;
  - variant properties: `variant=primary|secondary|ghost` (first value is the default);
  - booleans: `showIcon=true` (or the variant `island=false|true`); expressions in values: `{icon!=none}`,
    `{showIcon}`, `{!showIcon}`, `{a==b}`, `{a && b}`, `{a || b}`, `{active ? $accent : $muted}`. A value is
    false when it is empty, `false`, `0`, `no`, `off` or `none`. In a comparison the left side is a parameter
    and the right side is a literal (or a parameter). Spaces inside `{...}` need no quotes.
    `{name}` naming no parameter is an error that lists the parameters.
- `when prop=value [prop2=value2]` blocks after the root list overrides for that combination:
  `layer.prop=value` where `layer` is the name of a layer in the root (`root` is the root itself, and so is
  its name). Several `when` blocks can apply; later ones win. All conditions of one `when` must hold; a
  condition may list values (`when variant=secondary|ghost`); `when active` means `when active=true` and
  `when !active` means `when active=false`.
- A layer address is a chain of layer names (`card.title.color`); an unnamed layer is addressed by its kind,
  a repeated one by `kind[k]`. When the chain reaches a nested instance, the rest goes to that instance as its
  own override (`cta.label.color=#FFF` on a layer `cta` that is a `Button`). `layer.text="..."` sets content.
- Order inside an instance: parameter defaults, then the instance's parameters, then the matching `when`
  blocks, then `{...}` substitution, then the instance's root props, then its `layer.prop` overrides (these
  win), then slot children.
- A variant value that is not in the list, a `when` naming no parameter or no layer, and an instance key that
  is neither a parameter nor a property are errors with the choices listed.
- Instance: `Button [nodename] ["first text param"] variant=ghost size=sm w=fill`. Keys that are not
  parameters go to the instance root. `label.color=#000`, `lead.visible=false` override inner layers.
  Children written under an instance replace its `slot` (version 1 rules).
- In the editor a component appears as a component set: one tile per variant combination.

## 10. Fonts

Bundled families (all SIL Open Font License, files in `assets/fonts/`): **Inter** (default UI sans,
optical sizes), **Geist**, **Manrope**, **Plus Jakarta Sans**, **DM Sans**, **Space Grotesk**,
**Instrument Serif**, **Fraunces**, **Newsreader**, **JetBrains Mono**, **Geist Mono**. `underpaint fonts`
lists them with their weights and axes. A font file next to the document can be added with
`use font "MyFont.ttf"`; characters a font cannot draw fall back to Inter, then to a symbol font
(Noto Sans Symbols 2), and are reported by the checker when nothing can draw them. Weights are matched as CSS
does; a weight of 600 or more on a face that has no bold is emboldened, and `italic=true` on a family without
italics is slanted by 14 degrees, as browsers do. Variable fonts follow the size for their optical size axis.
An unknown family is a warning that names the bundled ones, and the text uses Inter.

## 11. Accessibility and intent

As in version 1: `role=button|link|input|checkbox|switch|tab|...`, `label="Close"` for icon-only controls,
`alt=` for images, `overlap=ok`, `ignore=check1,check2`, screen options `grid=4|8`, `target=24|44|48`
(default 44, and 24 on desktop screens 1280 wide or more).
New: `href="#"` and `name=` on a component parameter only affect code export.

## 12. Canonical printing

`underpaint fmt` and every save from the editor print the document in one canonical way:

- blocks in the order `use`, `tokens`, `styles`, `component`s, `page`s, one blank line between blocks and
  between the top-level frames of a page; other blank lines are dropped;
- a document whose only page is the implicit `Page 1` of a version 1 file prints its frames at the top level
  without a `page` line; as soon as there is a second page (or page props) every page is printed;
- token lines: `name value` without modes; with modes the names and the values are aligned in columns;
- `when` conditions on the `when` line, its overrides on one indented line per source line;
- content is always quoted; names are bare;
- props in their authored order; a prop changed in the editor keeps its place, a new prop goes at the end;
- comments on their own line stay attached to the following node (or token, style, block, page); comments
  after the last line stay at the end; trailing comments stay on their line;
- numbers printed without a trailing `.0` and with at most 2 decimals;
- values quoted only when they need it.

Parsing a printed file and printing it again gives the same bytes.
