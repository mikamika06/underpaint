# Format version 2 for agents

> Version 2 material: pages parse on main today; token modes, named styles, variants, `when` blocks,
> expressions and charts draw once core milestone 2 lands. `underpaint guide` does not print this file until
> then. The contract is `docs/FORMAT.md`; this page is the short version with the habits that work.

## What version 2 adds to `AGENTS.md`

```
use "underpaint:kit/onyx"            // the built-in kit and a theme

tokens modes=light,dark              // one value per mode
  brand   #5B5BD6   #8B8BFF

styles                               // named bundles, applied with style=name
  hero  size=57 lh=60 weight=650 tracking=-1.8

component Task title="Task" done=false|true note=none    // variants: first value is the default
  row root w=fill minh=52 py=12 gap=12 align=start role=checkbox
    row box w=20 h=20 radius=full stroke=1.5,$line2 align=center justify=center
      icon tick "check" size=13 sw=3 color=$onAccent visible=false
    col body grow=1 gap=4
      text name "{title}" style=body color=$ink w=fill
      text meta "{note}" style=footnote color=$muted visible={note!=none}
  when done=true
    box.fill=$accent tick.visible=true name.color=$subtle name.strike=true

page "Mobile" bg=#E9E9EC
  screen Today w=393 h=852 mode=dark fill=$bg
    ...
```

- **Pages** hold several screens side by side on a canvas; `x`/`y` place them.
- **Modes**: `mode=dark` on a screen or frame picks the second value of every token inside it.
- **Styles**: `style=title2`, or several `style=card,raised`; props written after win.
- **Variants**: `variant=a|b|c` in the component line; the instance picks one (`Task done=true`).
- **when blocks** list `layer.prop=value` overrides for a combination; later blocks win.
- **Expressions** in values: `{param}`, `{param!=none}`, `{flag}`, `{!flag}`. `visible={note!=none}` hides a
  layer when the parameter was not given; a hidden layer takes no space.
- **Charts**: `chart name kind=area|line|bar|donut|spark data="..."` (see `docs/FORMAT.md` section 6).
- **Grid**: `grid name cols=3 gap=2` lays children out in equal columns.

## Habits

- Put the design system in tokens and styles, not in raw values on each node. A screen that only uses `$tokens`
  and `style=` switches theme and mode for free.
- Use variants for states (selected, done, error, size), not copies of a component.
- Name every layer a `when` block or an instance override needs (`box`, `tick`, `name`).
- Keep components small and flat: one root, two or three levels.
