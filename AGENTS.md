# underpaint screen format (for agents)

Write a screen as an indented `.up` file, then run `underpaint check file.up --json` (or the MCP `check` tool).
Fix every `error`, re-check, repeat. Each defect has a node `path`, a source `line`, a `rect`, a `message` and a `fix`.

## File shape

```
tokens                                  // optional: name value, used as $name
  bg #FFFFFF
  ink #0F172A
  primary #2563EB
  s4 16
  h1 28/36/700                          // type style: size/line-height/weight
  body 16/24

component Button label="Button" tone=$primary   // params with defaults
  row h=48 px=20 radius=12 fill={tone} align=center justify=center role=button
    text label "{label}" style=$body weight=600 color=#FFFFFF

screen Login w=390 h=844 fill=$bg       // one file may hold several screens
  col page w=fill h=fill pad=24 gap=16
    text title "Welcome back" style=$h1 color=$ink
    Button "Sign in" w=fill             // instance: first string fills the first param
```

A line is `kind [name] ["text"] key=value ...`. Children are indented two spaces under their parent.
Quote values with spaces: `alt="Team photo"`. Comments start with `//`. `use "design.up"` imports tokens and components.
Name the nodes you will want to find later (`text title ...`); paths in reports look like `Login/page/title`.

## Node kinds

| kind | what it is |
|---|---|
| `screen` | the frame you are designing; needs `w` and `h` (`h=hug` for a scrolling page) |
| `row`, `col` | auto-layout frames (horizontal, vertical) |
| `stack` | children sit on top of each other (badges, image + caption); align with `align` (vertical) and `justify` (horizontal) |
| `frame` | like `col`; `dir=row` makes it a row |
| `rect` | a plain shape; `spacer` takes the free space |
| `divider` | a 1 px line: horizontal in a `col`, vertical in a `row`. Giving only `w` makes it horizontal, only `h` vertical (`or` between two `divider w=fill` in a row) |
| `text "..."` | text; `\n` breaks a line |
| `image "photo.jpg"` | local PNG or JPEG, path relative to the file; always give `alt`. A hug side follows the picture's aspect ratio |
| `icon "search"` | Lucide icon; `size=20`; `underpaint icons` lists names |
| `Capitalized` | an instance of a `component` |

## Layout (a flexbox subset)

- `w`, `h`: a number (fixed px), `fill` (take the free space in the parent), or `hug` (fit the content, the default).
- `minw maxw minh maxh`, `aspect=16:9`, `grow=1`.
- `gap=12`, `pad=16` or `pad=8,16` (y,x) or `pad=8,16,12,16` (top,right,bottom,left), `px=`, `py=`, `pt= pr= pb= pl=`.
  Padding belongs on frames, not on `text`. A negative gap (`gap=-8`) overlaps the children, as in an avatar pile.
- `align=start|center|end|stretch|baseline` places children across the axis; `justify=start|center|end|between|around|evenly` along it.
- `wrap=true` wraps a row onto more lines (`rowgap=` sets the line gap).
- `self=center` aligns one child differently.
- Absolute children: `pos=abs x=16 y=24` (or `right=`, `bottom=`); they do not take space in the flow.
- `clip=true` hides what spills out of a frame.

## Text

- `size=16 weight=400|500|600|700|bold lh=24 color=#0F172A align=left|center|right`, or `style=$body`.
- `tracking=0.5`, `underline=true`, `strike=true`, `case=upper`.
- **Text is one line and as wide as its content** unless it has `w=fill`, a number width, or `maxw`. Then it wraps.
  Paragraphs therefore need `w=fill`. A label that is too long for its button is reported as an overflow, in px.
- `maxlines=2` cuts wrapped text with an ellipsis (reported as a warning, so you know text was hidden).
- Font: Inter (all weights 100..900). Line height defaults to about 1.4x the size, on a 4 px step.

## Paint

- `fill=#2563EB` (also `#RGB`, `#RRGGBBAA`, `$token`, `white`, `transparent`, `linear(180,#FFFFFF,#F1F5F9)`).
- `stroke=#E2E8F0` or `stroke=2,#2563EB` (inside stroke; `border=` means the same), `radius=12` or `radius=12,12,0,0` or `radius=full`.
- `shadow=0,4,12,#0F172A1A` (x,y,blur[,spread],colour), or `shadow=sm|md|lg`.
- `opacity=0.6`, `visible=false`. Icons: `color=`, `sw=1.5` stroke width. Images: `fit=cover|contain|fill`, `radius=`.
- `color` set on a frame is inherited by the text and icons inside it.

## Components

- `component Name param=default ...` with one root node. Use `{param}` anywhere in its strings and values.
- Instance: `Name [nodename] ["first param"] param=value w=fill`. Keys that are not params go to the instance root.
- Override a named layer inside: `label.color=#000`, `label.text="New"`, `icon.visible=false`.
- Children written under an instance replace the component's bare `slot` line, in its place and direction.
  Without one they fill the layer named `slot`, or go at the end of the root.
- Paths in reports include the layers inside the instance: `Inbox/list/priya/body/preview`.

## Accessibility and intent

- `role=button|link|input|checkbox|switch|tab|...` marks a touch target; it must be at least 44x44 on phones and tablets and 24x24 on desktop screens (1280 wide or more). `target=48` on the screen for Android, `target=24|44` to choose.
- Icon-only buttons need `label="Close"`. Images need `alt="..."` (`alt=""` when decorative).
- `overlap=ok` on a node allows overlaps of that node and everything inside it (put it on the avatar pile's row).
  Prefer a `stack` for layering. `ignore=clipped,off-grid` silences checks on a subtree (for example a carousel that peeks).
- Screen options: `grid=4` or `grid=8` (default 4), `target=24|44|48`, `responsive=320..430` (the checker relays the screen out at both ends and at 375).
- Phone screens with a fixed height keep content out of the status bar (47 px on 390x844, 54 px on 393x852) and the 34 px home-indicator strip, unless you draw the status bar yourself (a row named `status` with "9:41").

## What `check` reports

| check | meaning |
|---|---|
| `overflow` | a node is bigger than its parent's content box, or text is wider than its own box; amount in px |
| `clipped` | text or an icon is cut off by a `clip=true` parent |
| `truncated` | `maxlines` hid text (warning) |
| `overlap` | flow siblings overlap, an absolute layer covers content, or text/icons collide |
| `contrast` | WCAG ratio of each text against the pixels really behind it (4.5:1, or 3:1 for 24 px+ / 18.66 px+ bold); icons need 3:1 (warning) |
| `touch-target` | an interactive node smaller than the target size |
| `off-grid` | a padding, gap, size or position not on the 4/8 px grid (warning) |
| `spacing` | one gap differs slightly from its siblings, or matching siblings use different padding (warning) |
| `outside` | a node extends past the screen edge (for a node that also overflows its parent, this is part of the overflow message) |
| `alt-text` | image without `alt`, or an interactive node with no text and no `label` |
| `align` | an icon off the centre of its row's text, mixed text sizes not on one baseline, a button's label off centre, a badge floating outside its card, an edge that misses its column or its repeated cousins by 1 to 3 px (warning) |
| `scale` | a gap, padding or radius off the spacing/radius tokens, a font size off the type tokens (warning) |
| `rhythm` | mixed gaps in one parent, text touching a card or image, sibling cards with different radii or heights, buttons in a row with different heights (warning) |
| `responsive` | something breaks only at another width of `responsive=` or at 375; `needed` is that width |
| `hierarchy` | the main heading not clearly bigger than body text, more than 6 font sizes (warning) |
| `palette` | a one-off colour almost equal to a token or a common colour (warning) |
| `measure` | wrapped body text over 80 or under 20 characters per line (warning) |
| `safe-area` | content under the phone status bar or in the home-indicator strip (warning) |
| `balance` | over half of a fixed-height screen is one empty band (warning) |
| `missing-image`, `syntax` | the image file failed to load; an unknown property, token, icon or component, or an emoji/character Inter cannot draw |

## Fixing

- Edit the file, or use `underpaint patch file.up ops.json` / the MCP `patch` tool:
  `[{"op":"set","path":"Login/page/signin","props":{"w":120}}, {"op":"token","name":"hint","value":"#64748B"}]`.
  Other ops: `unset`, `text`, `remove`, `insert` (`parent`, `index`, `source`), `replace` (`find`, `with`).
- Each defect's `fix` field gives a concrete value when one exists (a wider width, a darker colour).
- `underpaint diff old.up new.up` lists what moved and which defects were fixed or introduced.

## Commands

`render FILE [-o out.png|out.svg] [--overlay]`, `check FILE [--json] [--png overlay.png]`, `diff A B`, `patch FILE OPS`,
`layout FILE` (boxes as JSON), `measure "text" --size 16 --weight 600`, `icons [query]`, `fmt FILE`, `mcp`.
