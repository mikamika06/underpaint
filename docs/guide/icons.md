# Icons

Two complete open icon sets are built into the binary: every icon of Lucide and every icon of Phosphor in all six
weights. Nothing needs to be installed or fetched.

| set | icons | style | licence | write |
|---|---|---|---|---|
| Lucide 1.95 | 2,204 (and 329 old names that still work) | 24 px outline, round caps | ISC | `icon "heart"` or `icon "lucide:heart"` |
| Phosphor 2.1 | 1,512 x 6 weights | 256 grid, filled shapes | MIT | `icon "ph:heart"`, `ph:heart-fill`, `ph:heart-bold`, `ph:heart-duotone`, `ph:heart-light`, `ph:heart-thin` |

Props: `size=` (default 20), `color=`, and for Lucide `sw=` (stroke width, default 2). Phosphor weights replace
the stroke width: `-thin`, `-light`, regular, `-bold`, `-fill`, and `-duotone` (a 20 % tint under the outline).

## Finding a name

`underpaint icons QUERY` searches names, tags and categories of both sets and prints the best matches first, one
per line, as `name (three tags)`:

```
$ underpaint icons bank
ph:bank (banking checking money)
landmark (bank building capitol)
credit-card (bank purchase payment)
piggy-bank (money savings budget)
```

Search by what the icon means, not by what you think it is called: `icons face id` finds `scan-face`,
`icons wallet` finds `wallet` and `ph:wallet`, `icons ph:wallet` searches only Phosphor. The MCP `icons` tool
returns the same lines.

## Unknown names

A name that is in neither set does not break the screen. The renderer draws the closest icon by meaning and the
checker warns:

```
W syntax  unknown icon `bank`; drew `landmark` (closest by meaning); write `icon "landmark"` or search
          `underpaint icons bank`; close matches: ph:bank, landmark, credit-card, piggy-bank, ph:piggy-bank
```

Write the suggested name to silence the warning. When nothing is close, the check is an error and nothing is drawn.

## Choosing

- One family per screen. Lucide reads as precise and neutral (Linear, Vercel, Stripe). Phosphor reads warmer and
  has fills for active states and playful brands.
- Lucide at `sw=1.75` to `2` matches Inter text; at 16 px and below use `sw=2` to `2.5` so it does not get thin.
- Tab bars: outline for inactive tabs and the filled Phosphor weight (`ph:house-fill`) for the active one works
  well; with Lucide, colour alone marks the active tab.
- Icon tiles in list rows: 40 px square with radius 12, a 20 px icon, the tile in a soft tint of the icon colour.
- Common names that agents guess wrong: `house` (not home, though `home` works as an old name), `scan-face`
  (Face ID), `landmark` (bank), `arrow-left-right` (transfer), `chart-no-axes-column` (analytics),
  `circle-user` (profile), `ellipsis` (more), `ph:dots-three` (more, Phosphor).

## Licences

`assets/icons/LICENSE-lucide.txt` (ISC) and `assets/icons/LICENSE-phosphor.txt` (MIT). Both allow commercial use
and modification; keep the licence files with any copy of the data.
