# Screen patterns (version 2)

> Version 2 material: these recipes use the built-in kit, which draws once core milestone 2 lands on main.
> `underpaint guide` does not print this file until then.

Each pattern names the screen it was taken from in `kit/showcase/`. Open that file for the full source; the
skeletons below show the structure and the numbers that matter.

## Phone home with a hero number (fintech, health): `01-wallet`, `06-sleep`

```
screen Wallet w=393 h=852 mode=dark fill=$bg clip=true
  image glow "art:aura/7" w=393 h=480 pos=abs x=0 y=0 colors="#050506,#22301A,#3C5A12,#0F2B24,#6E8F1E" alt=""
  rect fade w=393 h=220 pos=abs x=0 y=260 fill=linear(180,#05050600,#050506)
  col page w=fill h=fill
    StatusBar
    row top w=fill px=20 gap=12 align=center            // avatar, search, two glass icon buttons
    col balance w=fill pt=16 pb=16 gap=4 align=center   // overline label, numeral, accounts pill
    row actions w=fill px=28 justify=between            // 4 round actions with captions under them
    row pots w=fill px=16 pt=20 gap=12                  // two small cards side by side
    col activity w=fill px=16 pt=12                     // one card: SectionHeader + 3 ListRows
    spacer
    TabBar
```

- The hero number uses `style=numeral` and sits on generated art faded into the background.
- Action circles are `IconButton size=lg` (56 px) with a `caption` under each; one is `solid`, the rest `soft`.
- Exactly three rows of recent activity; the screen ends with the tab bar.

## Full-bleed media (player, cover): `02-now-playing`

- The whole screen is `art:aura` in the cover's colours with a dark gradient over the lower half.
- Cover 344 px square, radius 12, two-layer shadow; title `title3`, artist `headline` at 65 % white.
- Scrubber and volume are 4 px tracks; transport icons are Phosphor fills at 40 and 52 px in 64 and 80 px hit areas.

## Detail with a photo and a sticky action (stay, product): `03-stay`

```
col page w=fill h=fill
  col upper w=fill gap=-24 overlap=ok          // the sheet rides 24 px up over the photo
    stack hero w=393 h=300 clip=true            // photo, top fade for the status bar, float buttons, counter
    col sheet w=fill pt=24 px=24 gap=16 radius=$radius.card,$radius.card,0,0 fill=$surface
  spacer
  row bar w=fill h=88 px=24 pb=12 justify=between stroke=1,$line sides=top   // price + Reserve
```

- Photo controls are `IconButton variant=float size=sm` (white discs with a soft shadow).
- A 150 px gradient from 65 % black at the top keeps the status bar readable on any photo.

## Desktop dashboard: `04-dashboard`

```
screen Overview w=1440 h=1024 fill=$surface target=32
  row app w=fill h=fill
    col sidebar w=248 h=fill px=12 py=16 gap=24 fill=$bg stroke=1,$line sides=right
    col main grow=1 h=fill
      row header w=fill h=64 px=32 gap=16 align=center stroke=1,$line sides=bottom
      col content w=fill px=32 pt=24 pb=20 gap=20
        row titlebar ...                       // greeting + Segmented range
        grid kpis w=fill cols=4 gap=16         // 4 Cards: Stat + a 40 px chart
        row middle w=fill gap=16 align=stretch // revenue area chart (grow) + donut card (360)
        Card root.p=0                          // table: TableHeader + 3 TableRows
```

- `target=32` on desktop screens: pointer targets, not fingers.
- KPI cards each get a different small chart (area, area, bar with the last bar highlighted, spark).
- Tables: fixed widths for number, method, status and date columns, `w=fill` for the name column, numbers
  right-aligned and tabular.

## Developer landing page: `07-landing`

- Dark `#08080A` page, `art:grid` (odd seed for lines) in indigo and violet behind the top 760 px, faded out.
- Nav 72 px: logo mark, five muted links, ghost "Log in", white "Start building".
- Hero: announcement pill, 72 px headline at `tracking=-2.4` on two lines, 19 px subline at 30 px leading, two
  `lg` buttons (white primary, translucent outline).
- A product frame below the fold line: an 8 px translucent bezel around a dark app with real rows and a chart.

## List-first productivity: `05-today`

- A local `Task` component (checkbox, title, meta row, tag chip) with a `done` variant; one line per task.
- Large `display` title with a coloured glyph, a week strip with the current day filled in ink, sections split by
  a small icon and a `headline`, a floating `IconButton variant=solid size=lg` at the bottom right.

## Ordering and commerce: `08-order`

- Big two-line question as the title, an outline `Search`, a row of `Chip`s, one featured card with a photo, a
  two-up rail of places, and an ink basket bar pinned above the home indicator.

## Onboarding: `09-welcome`

- A warm `art:aura` wash at the top fading into the page, two overlapping tilted-looking photo cards with white
  6 px frames, a `display` headline, one sentence, a page indicator, a full-width primary button and a ghost
  secondary.

## Profile: `10-profile`

- `art:noise` cover with a dark top gradient, glass icon buttons on it, an `xl` avatar with a 4 px ring riding
  44 px up into the cover (`gap=-44` on the wrapper), actions on the right, stats in one row, mutual followers
  with an `AvatarGroup`, `Tabs`, and a 3-column `grid` of `lib:` images with 2 px gaps.
