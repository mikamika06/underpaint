# Taste: the rules the showcase was judged by

A screen passes `check` when nothing overflows and every label can be read. That makes it correct, not good.
These rules are what separates the showcase screens (`kit/showcase/*.up`) from a bland first draft. Read them
before you write, and walk the checklist at the end before you call a screen done.

## Start from a reference, not from a blank file

Pick the product your screen should feel like and name it in your head: Revolut or Monzo for money, Apple Music
or Spotify for players, Airbnb for listings, Linear or Vercel for developer tools, Stripe for dashboards, Things
for to-do lists, Oura for health. Borrow its structure: what is biggest, where the actions sit, how dense the
lists are. Do not borrow its logo or name.

## Hierarchy: one big thing

- Every screen has exactly one element that is clearly the largest: a balance, a cover, a title, a hero photo.
  Make it big (40 to 72 px numbers, 33 to 57 px display titles) and give it room.
- Then two or three steps down: a headline (19 to 23 px), body (16 px), footnotes and captions (13 and 11 px).
  Steps are about 1.2x apart. Anything between steps reads as a mistake.
- Large text wants negative tracking: about -2 % of the size (48 px at `tracking=-1`, 72 px at `tracking=-2.4`).
  Small caps labels (`case=upper`, 11 to 12 px) want positive tracking around 0.6.
- Weight carries hierarchy as much as size: 600 for titles and values, 500 for row titles, 400 for body,
  never more than three weights on one screen.
- Numbers that line up (prices, times, table columns) are right-aligned in their column.

## Colour: neutral first, one accent

- Build the screen in neutrals (background, surface, ink, muted, subtle, line) and add one accent colour for the
  primary action and the active state. Two accents compete; three look like a toy.
- Text greys: ink for content, muted (#5D5D66 on light, #A1A1AB on dark) for secondary lines, subtle only for
  placeholders and disabled states. Check every grey for 4.5:1 on its real background.
- Status colours (success, warning, danger) appear only where they mean something: a delta, a badge, an error.
- Tints of the accent (8 to 12 % opacity) make soft badges and icon tiles; pure saturated fills are for one button.
- Dark screens are not inverted light screens: the background is near-black (#08080A to #0E0E12), surfaces step
  up by 4 to 6 % lightness, lines are white at 6 to 12 % opacity, and the accent is brighter than in light mode.
- A dark solid danger button needs a darker red than the danger text colour (white on #FF6B7A fails contrast).

## Space: group by distance

- Everything sits on the 4 px grid. Phone margins 16 or 20 px; desktop content padding 24 to 32 px.
- Related things are close (4 to 8 px between a title and its subtitle), groups are far (24 to 32 px between
  sections). If you need a divider to show that two things are separate, the space is wrong.
- Cards: 16 to 24 px padding, radius 16 to 24 on phones, 12 to 16 on desktop. The inner radius is the outer
  radius minus the padding.
- Rows in a list are the same height (56 to 64 px with a 40 px leading tile or avatar).
- A screen should be full but not crowded. Empty space at the bottom of a phone screen is better filled with the
  next useful thing (a basket bar, a second section, a pinned action) than left blank or stretched.

## Depth: one system

- Choose one: soft layered shadows (`0,1,2,#0000000A;0,8,24,#00000014`), or hairline borders (1 px `line`), or
  hard offset shadows for a playful brand (`4,4,0,#1A1423`). Do not mix two on one card.
- Photos and art get a radius and, on light backgrounds, a soft shadow; on dark backgrounds a faint 1 px white
  line at 8 to 10 % reads better than a shadow.
- Floating controls over photos (back, share, save) are white discs with a soft shadow, or glass discs on dark.

## Imagery: real pictures, never grey boxes

- People are `lib:portrait-*` avatars; music is `lib:album-*`; shops are `lib:product-*`; travel is `lib:place-*`;
  food is `lib:food-*`. A grey rectangle where a photo belongs makes the whole screen look unfinished.
- Colour fields come from `art:`: an `aura` behind a balance or a player, a `grid` behind a landing headline, a
  `waves` banner on a calm card, a `noise` marble as a profile cover. Pass the screen's own colours with `colors=`
  (first the ground, then the lights) so the art belongs to the screen.
- Text on a photo or on art always gets a gradient between them and a contrast check.

## Content: write it like the real product

- Real names, real places, prices with currency, times with minutes, dates in the current month.
  "Pellegrini Café · 08:41 · −€4.80" says more than "Transaction 1".
- Short labels: "Send", "Move", "Add money", not "Click here to send money".
- Use the true minus sign (−) for negative amounts and the en dash (–) for ranges.

## Phone chrome

- Status bar at the top (9:41, signal, wifi, battery; light glyphs over dark or photo backgrounds).
- A tab bar (4 or 5 items, 24 px icons, 11 px labels, active item in the accent or ink) or a home indicator at
  the bottom. Touch targets 44 px even when the visible control is smaller.

## The bland-screen checklist

Before you finish, answer each with yes:

1. Is there one element that is obviously the biggest?
2. Is there exactly one accent colour, used for the main action and the active state?
3. Are all sizes on the type scale and all spacing on the 4 px grid?
4. Does every photo slot hold a real `lib:` image, and does colour come from `art:` or photos rather than flat fills?
5. Is the content specific (names, amounts, times) and short?
6. Are repeated rows one component with one line each?
7. Is the bottom of the screen used (actions, tab bar, next section) rather than blank?
8. Would this screen look at home next to the reference product you picked?
9. Does `check` report zero errors, and did you look at the rendered PNG?
