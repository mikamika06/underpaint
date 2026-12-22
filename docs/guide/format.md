# Format version 2 for agents

The contract is `docs/FORMAT.md`; this page is the short version with the habits that work.

## What version 2 adds to `AGENTS.md`

```
use "underpaint:kit/onyx"            // the built-in kit and a theme

tokens modes=light,dark              // one value per mode
  brand   #5B5BD6   #8B8BFF

styles                               // named bundles, applied with style=name
  hero  size=57 lh=60 weight=650 tracking=-1.8

component Task title="Task" done=false|true note=none urgent=false
  row root w=fill minh=52 py=12 gap=12 align=start role=checkbox
    row box w=20 h=20 radius=full stroke=1.5,$line2 align=center justify=center
      icon tick "check" size=13 sw=3 color=$onAccent visible=false
    col body grow=1 gap=4
      text name "{title}" style=body color=$ink w=fill
      text meta "{note}" style=footnote color=$muted visible={note!=none}
    icon flag "ph:flag-fill" size=16 color=$brand visible={urgent}
  when done=true
    box.fill=$accent tick.visible=true name.color=$subtle name.strike=true

page "Mobile" bg=#E9E9EC
  screen Today w=393 h=852 mode=dark fill=$bg
    col page w=fill h=fill
      StatusBar
      col list w=fill px=20 gap=4
        text title "Today" style=hero color=$ink
        Task title="Pay the studio rent" note="Due Friday" urgent=true
        Task title="Morning run" done=true
        Task title="Call the framer"
      spacer
      HomeIndicator
```

- **Pages** hold several screens side by side on a canvas; `x`/`y` place them.
- **Modes**: `mode=dark` on a screen or frame picks the second value of every token inside it.
- **Styles**: `style=title2`, or several `style=card,raised`; props written after win.
- **Variants**: `done=false|true` in the component line (the first value is the default); the instance picks
  one (`Task done=true`).
- **when blocks** list `layer.prop=value` overrides for a combination; later blocks win.
- **Expressions** in values: `{param}`, `{param!=none}`, `{flag}`, `{!flag}`. `visible={note!=none}` hides a
  layer when the parameter was not given; a hidden layer takes no space.
- **Charts**: `chart name kind=area|line|bar|donut|spark data="..."` (see `docs/FORMAT.md` section 6).
- **Equal columns**: a `row` of children with `w=fill` (one row per line of a gallery or KPI strip).

## Habits

- Put the design system in tokens and styles, not in raw values on each node. A screen that only uses `$tokens`
  and `style=` switches theme and mode for free.
- Use variants for states (selected, done, error, size), not copies of a component.
- Name every layer a `when` block or an instance override needs (`box`, `tick`, `name`).
- Keep components small and flat: one root, two or three levels.
