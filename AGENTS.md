# underpaint screen format (for agents)

Write a screen as an indented `.up` file, then run `underpaint check file.up --json` (or the MCP `check` tool).
Fix every `error`, re-check, repeat. Each defect has a node `path`, a source `line`, a `rect`, a `message` and a `fix`.
Render it (`underpaint render file.up -o shot.png --scale 2`) and look at the picture before you call it done.

## File shape

```
tokens                                  // optional: name value, used as $name
  bg #F7F7F8
  ink #0B0B0F
  muted #5D5D66
  accent #2457D6
  title 28/34/700                       // type style: size/line-height/weight
  body 16/24

component Row title="Title" detail="" icon="circle"   // params with defaults
  row root w=fill h=64 gap=12 align=center role=button
    row tile w=40 h=40 radius=12 fill=#EDEDF0 align=center justify=center
      icon glyph "{icon}" size=20 color=$ink
    col body grow=1 gap=2
      text name "{title}" style=$body weight=500 color=$ink
      text sub "{detail}" size=13 lh=18 color=$muted

screen Settings w=393 h=852 fill=$bg    // one file may hold several screens
  col page w=fill h=fill px=20 gap=8
    text heading "Settings" style=$title color=$ink
    Row "Notifications" detail="Push, email" icon="bell"     // one line per row
    Row "Privacy" detail="Face ID, passcode" icon="scan-face"
```

A line is `kind [name] ["text"] key=value ...`. Children are indented two spaces under their parent.
Quote values with spaces: `alt="Team photo"`. Comments start with `//`. `use "design.up"` imports tokens and components.
Name the nodes you will want to find later (`text title ...`); paths in reports look like `Settings/page/title`.

## Node kinds

| kind | what it is |
|---|---|
| `screen` | the frame you are designing; needs `w` and `h` (`h=hug` for a scrolling page) |
| `row`, `col` | auto-layout frames (horizontal, vertical) |
| `stack` | children sit on top of each other (photo + caption, badge on avatar); `align` is vertical, `justify` horizontal |
| `frame` | like `col`; `dir=row` makes it a row |
| `rect` | a plain shape; `spacer` takes the free space |
| `divider` | a 1 px line: horizontal in a `col`, vertical in a `row` |
| `text "..."` | text; `\n` breaks a line |
| `image "..."` | a local PNG/JPEG, a library image `lib:name` or generated art `art:name/seed` (see Images); always give `alt` |
| `icon "name"` | 2,204 Lucide and 1,512 Phosphor icons (see Icons) |
| `Capitalized` | an instance of a `component` |

## Layout (a flexbox subset)

- `w`, `h`: a number (fixed px), `fill` (take the free space in the parent), `hug` (fit the content, the default), or `40%`.
- `minw maxw minh maxh`, `aspect=16:9`, `grow=1`.
- `gap=12`, `pad=16` or `pad=8,16` (y,x) or `pad=8,16,12,16`, `px=`, `py=`, `pt= pr= pb= pl=`.
  Padding belongs on frames, not on `text`. A negative gap (`gap=-8`) overlaps the children (avatar pile, a sheet
  that rides up over a photo); add `overlap=ok` on that frame.
- `align=start|center|end|stretch|baseline` places children across the axis; `justify=start|center|end|between|around|evenly` along it.
- `wrap=true` wraps a row onto more lines (`rowgap=` sets the line gap). `self=center` aligns one child differently.
- Absolute children: `pos=abs x=16 y=24` (or `right=`, `bottom=`); they do not take space in the flow.
- `clip=true` hides what spills out of a frame. Content must fit: there is no scrolling inside a screen. A list or
  gallery meant to run on below the fold takes `ignore=overflow,outside,safe-area` (or use `h=hug` on the screen).

## Text

- `size=16 weight=400|500|600|700 lh=24 color=#0B0B0F align=left|center|right`, or `style=$body`.
- `tracking=-0.4`, `underline=true`, `strike=true`, `case=upper`.
- **Text is one line and as wide as its content** unless it has `w=fill`, a number width, or `maxw`. Then it wraps.
  Paragraphs therefore need `w=fill`. A label too long for its button is reported as an overflow, in px.
- `maxlines=2` cuts wrapped text with an ellipsis (a warning, so you know text was hidden).
- `font="Fraunces"`: Inter is the default; also Geist, Manrope, Plus Jakarta Sans, DM Sans, Space Grotesk,
  Instrument Serif, Fraunces, Newsreader, JetBrains Mono and Geist Mono are built in. Big numbers and headlines
  look best with negative tracking: 48 px at `tracking=-1.4`.

## Paint

- `fill=#2457D6` (also `#RGB`, `#RRGGBBAA`, `$token`, `white`, `transparent`, `linear(180,#00000000,#000000CC)`).
- `stroke=#E6E6EA` or `stroke=2,#2457D6`, `radius=12` or `radius=24,24,0,0` or `radius=full`.
- `shadow=0,1,2,#0000000F` (x,y,blur[,spread],colour) or `shadow=sm|md|lg`. `opacity=0.6`, `visible=false`.
- `color` on a frame is inherited by the text and icons inside it.

## Icons

- Lucide, outline: `icon "heart" size=20 color=$ink sw=1.75` (or `lucide:heart`). Phosphor in six weights:
  `ph:heart` (regular), `ph:heart-fill`, `ph:heart-bold`, `ph:heart-duotone`, `ph:heart-light`, `ph:heart-thin`.
- Search by meaning: `underpaint icons bank` finds `ph:bank`, `landmark`, `piggy-bank`; `underpaint icons face id`
  finds `scan-face`. Results are `name (tags)`, best first.
- An unknown name draws the closest icon by meaning and warns: ``unknown icon `bank`; drew `landmark` ``. Write the
  name it suggests to silence the warning.
- One family per screen: all Lucide, or all Phosphor in one weight (filled weight for the active tab is fine).
  Lucide pairs with Inter at 1.75 to 2 stroke; Phosphor `-bold` and `-fill` suit playful or dense screens.

## Images: library and generated art

- `image "lib:album-01" w=344 h=344 radius=12 fit=cover alt="..."`: 42 built-in photos, generated for this project
  and licensed with it. `underpaint images` lists them; `underpaint images music` searches. 12 portraits
  (`lib:portrait-01..12`, use them for avatars), 10 album covers, 6 products, 6 places, 4 food, 4 textures.
- `image "art:aura/7" colors="#0B0A24,#2E2F94,#5A2A8C,#B8923F" alt=""`: artwork drawn at any size, the same
  every time for the same seed. Kinds: `aura` (soft mesh light), `grain` (gradient with film grain), `blobs`,
  `waves` (paper-cut bands), `rings` (topographic lines), `grid` (lines for odd seeds, dots for even ones, glowing
  at one spot), `noise` (marble). Change the seed for another composition.
- `colors=`: **the first colour is the ground, the rest are the lights**. Dark ground for a night hero, the brand
  colour as a light. One colour alone gives a ground and a light derived from it.
- Uses: a hero or header background under a fade (`rect fill=linear(180,#0B0A2400,#0B0A24)`), a card cover, a
  wind-down banner, a profile cover. Put a gradient between art or a photo and any text on it, then check contrast.

## Components (one line per row or card)

- `component Name param=default ...` with one root node. Use `{param}` anywhere in its strings and values.
- Instance: `Name [nodename] ["first param"] param=value w=fill`. Keys that are not params go to the instance root.
- Override a named layer inside: `label.color=#000`, `name.text="New"`, `glyph.visible=false`.
- Children written under an instance replace the component's `slot` line (or fill the layer named `slot`).
- Whenever a screen repeats a shape (list rows, cards, tabs, chips, table rows), write one component and one line
  per item. It keeps the file short, the rows identical and the fixes in one place.
- Start from the built-in kit: `use "underpaint:kit"` (or a theme: `underpaint:kit/onyx`, `linen`, `pop`, `sage`,
  `coral`) gives light and dark tokens, named text styles and 34 components with variants: StatusBar, NavBar,
  TabBar, Button, IconButton, ListRow, Card, Stat, Badge, Chip, Avatar, Toast and more. `underpaint kit` lists
  them with their parameters; `underpaint guide kit` shows how to use them, `guide patterns` gives screen
  recipes and `guide format` the version 2 syntax (styles, modes, variants, `when` blocks).

## Taste in one screen

- One accent colour; everything else neutral. Text in 2 or 3 greys: ink, muted (`#5D5D66` on light), subtle.
- A type scale with real steps (11, 13, 16, 19, 23, 28, 33, 40, 48, 57): one big thing per screen, then body.
- Spacing on the 4 px grid; 16 or 20 px screen margins on phones, 24 to 32 on desktop; group by space, not by lines.
- Depth with soft layered shadows (`0,1,2,#0000000A` plus `0,8,24,#00000014`) or with one 1 px line, not both heavy.
- Real content: real names, prices, times, addresses. Use `lib:` portraits for people and `art:` for colour.
- Status bar (`9:41`, signal, wifi, battery) at the top of phone screens, a 44 px tab bar or home indicator at the bottom.
- `underpaint guide taste` has the full rules and the bland-screen checklist.

## Accessibility and intent

- `role=button|link|input|checkbox|switch|tab|...` marks a touch target; it must be at least 44x44 on phones and
  tablets and 24x24 on desktop screens (1280 wide or more); `target=48` on the screen for Android, `target=24|44`
  to choose. A small visual control can sit inside a 44 px hit area: `row root w=44 h=44 role=button` holding a
  32 px disc.
- Icon-only buttons need `label="Close"`. Images need `alt="..."` (`alt=""` when decorative).
- `overlap=ok` allows overlaps of that node and everything inside it. `ignore=clipped,off-grid` silences checks on a subtree.
- Screen options: `grid=4` or `grid=8` (default 4), `target=24|44|48`, `responsive=320..430` (the checker lays the
  screen out again at both ends and at 375).
- Phone screens with a fixed height keep content out of the status bar (47 px on 390x844, 54 px on 393x852) and the
  34 px home-indicator strip, unless you draw the status bar yourself (a row named `status` with "9:41").

## What `check` reports

| check | meaning |
|---|---|
| `overflow` | a node is bigger than its parent's content box, or text is wider than its own box; amount in px |
| `clipped` | text or an icon is cut off by a `clip=true` parent |
| `truncated` | `maxlines` hid text (warning) |
| `overlap` | flow siblings overlap, an absolute layer covers content, or text/icons collide |
| `contrast` | WCAG ratio of each text against the pixels really behind it (4.5:1, or 3:1 for large text); icons 3:1 (warning) |
| `touch-target` | an interactive node smaller than the target size |
| `off-grid` | a width, height or gap not on the 4 px grid (warning) |
| `spacing` | one gap differs slightly from its siblings (warning) |
| `outside` | a node extends past the screen edge |
| `alt-text` | image without `alt`, or an interactive node with no text and no `label` |
| `missing-icon` | an unknown icon name: a warning when a substitute was drawn (both names), an error when nothing was drawn; the fix lists the three closest real names |
| `missing-image`, `syntax` | an image failed to load; an unknown property, token or component, or a character Inter cannot draw |
| `align` | an icon off the centre of its row's text, mixed sizes not on one baseline, a label off centre, an edge 1 to 3 px off its column (warning) |
| `scale` | a gap, padding or radius off the spacing/radius tokens, a font size off the type tokens (warning) |
| `rhythm` | mixed gaps in one parent, text touching a card or image, sibling cards with different radii or heights (warning) |
| `responsive` | something breaks only at another width of `responsive=` or at 375; `needed` is that width |
| `hierarchy` | the main heading not clearly bigger than body text, more than 6 font sizes or 3 font families (warning) |
| `palette` | a one-off colour almost equal to a token or a common colour (warning) |
| `measure` | wrapped body text over 80 or under 20 characters per line (warning) |
| `safe-area` | content under the phone status bar or in the home-indicator strip (warning) |
| `balance` | over half of a fixed-height screen is one empty band (warning) |
| `token-contrast` | a colour pair of your tokens (text on its background, `onAccent` on `accent`, `accent` on `bg`) under its ratio in some mode; the fix is a `token` op with a value that passes (warning) |

## Fixing

A person may edit the same file between your calls. When a tool says it was changed outside, keep those changes:
use `patch`, or `read` before you `write`. `write` refuses to overwrite them unless `force` is true, which erases
the person's edits.

- Edit the file, or use `underpaint patch file.up ops.json` / the MCP `patch` tool:
  `[{"op":"set","path":"Settings/page/heading","props":{"size":32}}, {"op":"token","name":"muted","value":"#55555E"}]`.
  Other ops: `unset`, `text`, `remove`, `insert` (`parent`, `index`, `source`), `replace` (`find`, `with`).
  A prop the node or component does not have fails the patch, and the error lists the valid settings.
  A failing batch changes nothing and names every failing op at once; send the whole batch again with those fixed.
- To rebrand, use one `theme` op: `{"op":"theme","accent":"#C2410C","font":"Manrope","radius":12}` (each key
  optional; `title_font` for display and title styles). It writes the whole accent family in every mode with
  contrast checked, moves the theme's neutrals that were tinted with the old accent to the new hue, sets the font
  of every text style and every radius, and lists what it wrote with the contrast ratios.
  Do not rewrite the `tokens` block with `replace`. One token: `{"op":"token","name":"accent","value":"#C2410C"}`
  sets light and derives dark (or give `"values":{"dark":"#F97316"}`). `{"op":"token","name":"tile","values":{"dark":"#25342A"}}`
  keeps the light value and adds the dark one.
- To add dark mode to a kit document, keep every colour a token: the kit has dark values and derives the dark
  value of any token you override with one colour. Then look at it with `render` and `modes:"all"`; the
  `token-contrast` check reports a pair of your tokens that fails in any mode, with a value that passes.
- To save every screen as a PNG, call `render` once with `out` set to a folder: it writes `<screen>.png` for each.
- To see and save light and dark, call `render` once with `modes:"all"` and `out` set to a folder: it writes
  `<screen>.png` and `<screen>-dark.png` for every screen and lists the defects of each mode.
- Each defect's `fix` field gives a concrete value when one exists (a wider width, a darker colour).
- Contrast on a photo or art: add a gradient between the image and the text, darken the art colours, or move the text.
- `underpaint diff old.up new.up` lists what moved and which defects were fixed or introduced.

## Commands

`render FILE [-o out.png|out.svg] [--scale 2] [--overlay] [--modes all]`, `check FILE [--json] [--png overlay.png]`, `diff A B`,
`patch FILE OPS`, `layout FILE`, `measure "text" --size 16 --weight 600`, `icons [query]`, `images [query]`, `kit`,
`fonts`, `guide [taste|icons|images|kit|patterns|format]`, `fmt FILE`, `mcp`.
