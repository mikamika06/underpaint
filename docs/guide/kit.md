# The built-in kit

`use "underpaint:kit"` gives a complete design system in one line: colour roles in light and dark, a type
scale, spacing, radii, layered shadows, named text styles and 34 components with variants. A theme changes the
personality of all of it: `use "underpaint:kit/onyx"`. `underpaint kit` prints the list below from the binary.

```
use "underpaint:kit/linen"

page "Today"
  screen Today w=393 h=852 fill=$bg
    col page w=fill h=fill
      StatusBar
      NavBar title="Today" variant=large action="ellipsis"
      col list w=fill px=20
        ListRow title="Send the proposal to Inês" detail="09:30 · Draft in Notes" icon="send" divider=true
        ListRow title="Call the framer" detail="Ask for oak, not walnut" icon="phone"
      spacer
      TabBar
        TabItem icon="ph:sun-fill" label="Today" active=true
        TabItem icon="ph:calendar-blank" label="Upcoming"
        TabItem icon="ph:tray" label="Inbox"
```

## Themes

| theme | personality | type | showcase |
|---|---|---|---|
| `graphite` (default) | neutral, precise, monochrome accent (ink), Vercel and Linear | Inter | `04-dashboard`, `07-landing`, `10-profile` |
| `onyx` | dark premium fintech, lime accent, pill controls | Geist, Geist Mono numbers | `01-wallet` |
| `coral` | bright consumer and travel, coral accent, generous radii | Manrope | `03-stay` |
| `linen` | warm editorial paper, terracotta accent | Instrument Serif titles, Inter text | `05-today`, `09-welcome` |
| `sage` | calm green wellness, soft shadows, round corners | Fraunces titles, DM Sans text | `06-sleep` |
| `pop` | playful bright cream, ink outlines, hard offset shadows, orange accent | Space Grotesk titles, Plus Jakarta Sans text | `08-order` |

A theme only overrides tokens and styles, so every component works in every theme. Set `mode=dark` on a screen
(or a frame) to switch every `$token` inside it to its dark value.

**Rebrand.** Pick the closest theme, then one patch op: `{"op":"theme","accent":"#C2410C","font":"Manrope",
"radius":12}` (each key optional, `title_font` for display and title styles). It writes `accent`, `accent.soft`,
`accent.ink`, `onAccent`, `focus` and the tokens that shared the old accent (`link`, `chart.1`) for light and dark,
fitted to contrast, puts the font on every text style and scales every radius from `radius.card`. The reply lists
each value per mode with its contrast ratios.

**Dark mode.** Keep colours as tokens and the kit does it: every kit token has a dark value, and a token you
override with one colour (`accent.soft #FCEADF`) gets a dark value derived from the theme's own light-to-dark move,
checked for contrast. Raw hex on nodes stays the same in dark. Look at every screen in both modes with `render`
and `modes:"all"`; `token-contrast` in `check` names a pair of your tokens that fails in a mode and the value that
fixes it.

## Tokens

| group | names |
|---|---|
| surfaces | `bg` (page), `surface` (cards, sheets), `surface2` (fields, soft buttons), `surface3` (tracks), `glass` (translucent, with `bgblur`), `scrim` |
| text | `ink` (content), `muted` (secondary, 4.5:1 on bg and surface), `subtle` (placeholders, meta) |
| lines | `line` (hairlines, dividers), `line2` (control borders) |
| accent | `accent` (primary fill), `accent.soft` (tint), `accent.ink` (accent-coloured text), `onAccent` (text on accent), `link`, `focus` |
| status | `success`, `warning`, `danger` (text and icons), `*.soft` (tints), `*.solid` (fills under white text) |
| inverse | `inverse`, `onInverse` (toasts and tooltips) |
| palette | `red orange amber lime green teal cyan blue indigo violet pink`, `chart.1` .. `chart.5` (per mode) |
| space | `space.0` .. `space.24` on the 4 px grid (`space.4` = 16) |
| radius | `radius.xs 6`, `sm 8`, `md 12`, `lg 16`, `xl 20`, `2xl 28`, `full`; roles `radius.control`, `radius.card`, `radius.sheet` |
| type | `font.xs 11`, `sm 13`, `md 16`, `lg 19`, `xl 23`, `2xl 28`, `3xl 33`, `4xl 40`, `5xl 48`, `6xl 57`, `7xl 69` (ratio 1.2) |
| depth | `shadow.1` .. `shadow.4` (two layers each, per mode), `shadow.focus` |

## Styles

`style=title2` applies a bundle; later props on the line win (`style=body color=$muted`).

| style | use |
|---|---|
| `display` | the one huge title on a screen (48) |
| `title1`, `title2`, `title3` | page titles and section heroes (33, 28, 23) |
| `headline` | card and section titles, list headers (19) |
| `body`, `bodyStrong` | content text (16) |
| `footnote` | secondary lines, meta (13) |
| `label` | buttons, tabs, field labels (13, 550) |
| `caption`, `overline` | 11 px meta; uppercase tracked section labels |
| `numeral` | big tabular numbers: balances, scores (40) |
| `mono` | code, hashes, keyboard |
| `card`, `panel` | container bundles: raised card with hairline, flat panel |

## Components

Instance syntax: `Name ["first text"] param=value variant=x layer.prop=value`. The first quoted string fills the
first text parameter. Any `layer.prop=` reaches inside (`root.w=fill`, `label.color=$ink`, `disc.fill=#FFFFFF`).
Children written under a container component (Card, Segmented, Tabs, TabBar, AvatarGroup, TableRow, Sheet,
ListRow) go into its slot.

| component | parameters (first variant value is the default) | notes |
|---|---|---|
| `StatusBar` | `time="9:41" tone=auto\|light\|dark island=false\|true` | `tone=light` over photos and dark art |
| `HomeIndicator` | `tone=auto\|light\|dark` | bottom of phone screens without a tab bar |
| `Button` | `label variant=primary\|secondary\|outline\|ghost\|danger size=md\|sm\|lg icon trail` | `icon="plus"` leads, `trail="arrow-right"` follows; `root.w=fill` for full width |
| `IconButton` | `icon label variant=ghost\|soft\|outline\|solid\|glass\|float size=md\|sm\|lg` | always 44 px hit area; `sm` shows a 32 px disc; `float` is the white disc over photos |
| `Input` | `label text icon hint state=empty\|filled\|focus\|error\|disabled` | `label=none` hides the label |
| `Search` | `text shortcut variant=soft\|outline\|glass` | `shortcut="⌘K"` |
| `Select` | `label text icon state=default\|open\|disabled` | |
| `Checkbox`, `Radio`, `Switch` | `label checked` / `label selected` / `label on` | |
| `Segmented` + `Segment` | `Segment label active` | segments share the width |
| `Tabs` + `Tab` | `Tab label active count` | underline tabs |
| `Chip` | `label icon selected size=md\|sm` | filters |
| `Badge` | `label tone=neutral\|accent\|success\|warning\|danger variant=soft\|solid\|outline dot` | |
| `Avatar` | `src initials kind=photo\|initials size=md\|xs\|sm\|lg\|xl ring` | 40, 24, 32, 56, 88 px |
| `AvatarGroup` | children: Avatars | overlapping pile |
| `Card` | `variant=raised\|outline\|flat\|tinted` | children in the slot; `root.p=` and `root.gap=` adjust |
| `SectionHeader` | `title action` | `action=none` hides the link |
| `ListRow` | `title detail icon value trail tone=default\|accent\|danger divider` | a child (Avatar, custom tile) replaces the icon tile |
| `NavBar` | `title lead action variant=inline\|large` | |
| `TabBar` + `TabItem` | `TabItem icon label active` | 84 px with the home area |
| `SidebarItem` | `icon label active count` | desktop navigation |
| `TableHeader`, `TableRow` | children: cells | fixed-width cells, `w=fill` for the main column |
| `Stat` | `label value delta trend=up\|down\|flat` | a chart can follow in the slot |
| `Progress` | `value tone size=md\|sm\|lg` | `value=64` is percent |
| `Slider` | `value label` | |
| `Toast` | `message icon action tone=neutral\|success\|danger` | inverse surface |
| `Sheet` | `title detail` | bottom sheet with grabber; content in the slot |
| `EmptyState` | `icon title body action` | |
| `Kbd` | `keys` | |

## Rules of use

- Compose screens from kit components first; write a local `component` only for what the kit lacks, built from
  kit tokens and styles so it follows the theme.
- Do not restyle a kit component per instance to make it look different; pick a variant or another theme.
- Raw colours are fine for art, photos overlays and brand marks; everything else uses tokens.
- Look at `kit/previews/components.up` (light and dark) and the showcase screens before writing your own.
