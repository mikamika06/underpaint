# kestrel / home

Prompt: Design the home screen of Kestrel, a premium banking app: balance, cards, quick actions, recent transactions. iPhone, dark.

Model claude-opus-5-6 · Claude Code 2.1.355 · wall 81 s · turns 13 · tool calls 12 (canvas 1, check 1, guide 3, icons 1, images 1, patch 2, render 2, write 1) · tool errors 0 · cost $0.530
Tokens: input 10, cache write 39821, cache read 97374, output 9594
**call mcp__underpaint__guide** `{}`

> **result** mcp__underpaint__guide: # underpaint screen format (for agents)\n\nWrite a screen as an indented `.up` file, then run `underpaint check file.up --json` (or the MCP `check` tool).\nFix every `error`, re-check, repeat. Each defect has a node `path`, a source `line`, a `rect`, a `message` and a `fix`.\nRender it (`underpaint render file.up -o shot.png --scale 2`) and look at the picture before you call it done.\n\n## File shape\n\n```\ntokens                                  // optional: name value, used as $name\n  bg #F7F7F8\n  ink #0B0B0F\n  muted #5D5D66\n  accent #2457D6\n  title 28/34/700                       // type style: size/line-height/weight\n  body 16/24\n\ncomponent Row title="Title" detail="" icon="circle"   // params with defaults\n  row root w=fill h=64 gap=12 align=center role=button\n    row tile w=40 h=40 radius=12 fill=#EDEDF0 align=center justify=center\n      icon glyph "{icon}" size=20 color=$ink\n    col body grow=1 gap=2\n      text name "{title}" style=$body weight=500 color=$ink\n      text sub "{detail}" size=13 lh=18 color=$muted\n\nscreen Settings w=393 h=852 fill=$bg    // one file may hold several screens\n  col page w=fill h=fill px=20 gap=8\n    text heading "Settings" sty... (12745 chars)

**call mcp__underpaint__guide** `{"topic": "taste"}`

> **result** mcp__underpaint__guide: # Taste: the rules the showcase was judged by\n\nA screen passes `check` when nothing overflows and every label can be read. That makes it correct, not good.\nThese rules are what separates the showcase screens (`kit/showcase/*.up`) from a bland first draft. Read them\nbefore you write, and walk the checklist at the end before you call a screen done.\n\n## Start from a reference, not from a blank file\n\nPick the product your screen should feel like and name it in your head: Revolut or Monzo for money, Apple Music\nor Spotify for players, Airbnb for listings, Linear or Vercel for developer tools, Stripe for dashboards, Things\nfor to-do lists, Oura for health. Borrow its structure: what is biggest, where the actions sit, how dense the\nlists are. Do not borrow its logo or name.\n\n## Hierarchy: one big thing\n\n- Every screen has exactly one element that is clearly the largest: a balance, a cover, a title, a hero photo.\n  Make it big (40 to 72 px numbers, 33 to 57 px display titles) and give it room.\n- Then two or three steps down: a headline (19 to 23 px), body (16 px), footnotes and captions (13 and 11 px).\n  Steps are about 1.2x apart. Anything between steps reads as a mistak... (6053 chars)

**call mcp__underpaint__guide** `{"topic": "reference"}`

> **result** mcp__underpaint__guide: # The `.up` format, version 2 (contract)\n\nThis is the reference every part of Underpaint builds against: the parser and printer, the editor, the\nexporters, the checker, the built-in kit and the agent guide. It extends the version 1 format (the\n`tests/corpus-*` screens must keep parsing and keep their meaning). The agent guide (`AGENTS.md`, printed by\n`underpaint guide`) is a shorter teaching version of this file.\n\nA document is a text file. Indentation is two spaces. `//` starts a comment. A line is\n\n```\nkind [name] ["content"] key=value key="value with spaces" ...\n```\n\nValues never contain spaces unless quoted (spaces inside `{...}` expressions are fine). Numbers are pixels; a\n`px`, `pt`, `dp` or `sp` suffix is accepted and ignored. Lists inside a value use `,`; several paints or effects in one\nvalue are separated by `;`.\n\n## 1. Top-level blocks\n\n```\nuse "kit.up"                       // import tokens, styles and components (path relative to this file)\nuse "underpaint:kit"               // the built-in kit (section 9)\n\ntokens modes=light,dark            // modes are optional; without them each token has one value\n  bg        #FFFFFF  #0B0B0C       // one va... (19223 chars)

**call mcp__underpaint__icons** `{"query": "ph:contactless"}`

> **result** mcp__underpaint__icons: ph:contactless-payment (purchase credit card)\nph:user (person users profile)\nph:user-gear (person users profile)\nph:user-plus (person users profile)\nph:user-check (person users profile)\nph:user-minus (person users profile)\nph:user-circle (person users profile)\nph:user-square (person users profile)\nph:user-rectangle (person users profile)\nph:user-circle-gear (person users profile)\nph:user-circle-plus (person users profile)\nph:user-circle-check (person users profile)\nph:user-circle-minus (person users profile)\nph:user-circle-dashed (person users profile)

**call mcp__underpaint__images** `{"query": "portrait woman"}`

> **result** mcp__underpaint__images: lib:portrait-01  639x800  Woman in her late twenties with a short black bob and a cream knit sweater  (woman, young, asian, korean, bob, sweater, warm, beige, calm, avatar)\nlib:portrait-03  639x800  Woman in her sixties with silver hair and a white linen shirt by the sea  (woman, older, senior, grey, silver, hair, sea, coast, avatar)\nlib:portrait-05  639x800  Woman in her forties with dark curly hair and a terracotta blouse  (woman, latina, mexican, curly, terracotta, warm, avatar)\nlib:portrait-07  639x800  Young woman with long box braids and a mustard top under a blue sky  (woman, young, black, african, braids, yellow, sky, avatar)\nlib:portrait-09  639x800  Woman in her thirties with red hair and freckles in an autumn park  (woman, red, hair, freckles, irish, autumn, green, avatar)\nlib:portrait-12  639x800  Woman in her thirties wearing a sage green hijab  (woman, south-asian, pakistani, hijab, muslim, green, avatar)\nlib:portrait-02  639x800  Man in his thirties with a short beard and an olive overshirt in front of green leaves  (man, black, african, beard, green, outdoor, avatar)\nlib:portrait-04  639x800  Young man with curly black hair and a denim jacket in golden light ... (2030 chars)

**call mcp__underpaint__write** `{"path": "kestrel.up"}`

```
// Kestrel: slate and rufous, taken from the bird's own plumage
tokens
  bg #0B0E12
  surface #171B21
  ink #F2F4F6
  muted #9BA5B1
  line #FFFFFF14
  accent #E88F5C
  onAccent #1E0E05
  positive #8CCBA4

component Action label="Send" icon="ph:arrow-up-right" tone=quiet|primary
  col root w=fill h=72 radius=16 gap=8 fill=$surface align=center justify=center role=button
    icon glyph "{icon}" size=24 color=$ink
    text label "{label}" size=13 lh=16 weight=500 color=$ink
  when tone=primary
    root.fill=$accent glyph.color=$onAccent label.color=$onAccent

component Txn name="Merchant" detail="" amount="" icon="ph:coffee" tone=out|in
  row root w=fill h=56 gap=12 align=center role=button
    row tile w=40 h=40 radius=12 fill=$surface align=center justify=center
      icon glyph "{icon}" size=20 color=$ink
    col body grow=1 gap=0
      text name "{name}" size=15 lh=20 weight=500 color=$ink
      text detail "{detail}" size=13 lh=16 color=$muted
    text amount "{amount}" size=15 lh=20 weight=500 color=$ink tabular=true
  when tone=in
    amount.color=$positive

component BankCard name="Everyday" number="4092" amount="" ground=$accent feather=#C96F3E bar=#4A1F0C ink=$onAccent
  stack root w=272 h=152 radius=20 fill={ground} clip=true role=button overlap=ok
    free plumage w=272 h=152
      path f1 x=88 y=-20 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{feather}
      path b1 x=88 y=-20 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{bar} dash=5,19
      path f2 x=122 y=-4 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{feather}
      path b2 x=122 y=-4 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{bar} dash=7,19
      path f3 x=156 y=12 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{feather}
      path b3 x=156 y=12 w=220 h=190 d="M0 190 C70 170 160 110 220 0" vw=220 vh=190 stroke=22,{bar} dash=9,19
    col face w=fill h=fill pad=16 justify=between
      col top gap=0
        text name "{name}" size=15 lh=20 weight=600 color={ink}
        text number "•• {number}" size=13 lh=16 weight=500 color={ink} tabular=true
      text amount "{amount}" size=20 lh=24 weight=600 tracking=-0.4 color={ink} tabular=true

component Tab label="Home" icon="ph:house" active=false|true
  col root w=fill h=48 gap=4 align=center justify=center role=tab
    icon glyph "{icon}" size=24 color=$muted
    text label "{label}" size=11 lh=12 weight=500 color=$muted
  when active=true
    glyph.color=$accent label.color=$ink

screen Home w=393 h=852 fill=$bg
  row status w=fill h=54 px=32 pt=12 align=center justify=between
    text time "9:41" size=15 lh=20 weight=600 color=$ink
    row glyphs gap=4 align=center
      icon "ph:cell-signal-full-fill" size=20 color=$ink
      icon "ph:wifi-high-fill" size=20 color=$ink
      icon "ph:battery-full-fill" size=24 color=$ink
  row header w=fill h=44 px=20 align=center justify=between
    row profile w=44 h=44 align=center role=button label="Profile"
      image avatar "lib:portrait-03" w=36 h=36 radius=full fit=cover alt="Your profile photo"
    text brand "Kestrel" size=15 lh=20 weight=600 color=$ink
    row alerts w=44 h=44 align=center justify=end role=button label="Notifications"
      icon "ph:bell" size=24 color=$ink
  col balance w=fill px=20 pt=8 gap=0
    text label "Total balance" size=13 lh=20 color=$muted
    text total "£48,214" size=56 lh=64 weight=500 tracking=-2 color=$ink tabular=true
      span ".60" color=$muted
    text delta "+£1,284.10" size=13 lh=20 weight=500 color=$positive tabular=true
      span " in December" color=$muted weight=400
  row actions w=fill px=20 pt=20 gap=8
    Action "Send" icon="ph:arrow-up-right" tone=primary
    Action "Request" icon="ph:arrow-down-left"
    Action "Exchange" icon="ph:arrows-left-right"
    Action "Add money" icon="ph:plus"
  row cards w=fill pl=20 pt=20 gap=12 ignore=overflow,outside
    BankCard everyday "Everyday" number="4092" amount="£6,420.18"
    BankCard reserve "Reserve" number="7715" amount="£41,794.42" ground=#5F7184 feather=#4C5D6F bar=#1C252F ink=#FFFFFF
  col recent w=fill px=20 pt=8
    row head w=fill h=44 align=center justify=between
      text title "Recent" size=20 lh=24 weight=600 tracking=-0.4 color=$ink
      row all h=44 align=center role=link
        text "See all" size=13 lh=20 weight=500 color=$muted
    Txn "Marlow Coffee" detail="Today, 08:52" amount="−£4.80" icon="ph:coffee"
    Txn "Hartwell Studio" detail="Today, 07:00 · Salary" amount="+£5,150.00" icon="ph:briefcase" tone=in
    Txn "Northline Rail" detail="Yesterday, 18:16" amount="−£62.40" icon="ph:train"
    Txn "Finch & Daughters" detail="Yesterday, 13:05" amount="−£38.25" icon="ph:basket"
  spacer
  row tabs w=fill h=84 px=12 pb=32 pt=4 align=start stroke=1,$line sides=top
    Tab "Home" icon="ph:house-fill" active=true
    Tab "Payments" icon="ph:arrows-down-up"
    Tab "Savings" icon="ph:piggy-bank"
    Tab "Insights" icon="ph:chart-line-up"
  rect homebar pos=abs x=128 bottom=8 w=136 h=4 radius=full fill=$ink ignore=safe-area

```

> **result** mcp__underpaint__write: Wrote kestrel.up (94 lines, 1 screen).\nHome 393x852: 2 errors, 0 warnings\n  D1 error syntax at Home/cards/everyday/plumage (line 32): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D2 error touch-target at Home/recent/head/all (line 82): link all is 41x44 px; touch targets need at least 44x44 px Fix: set w=44 (or minw/minh) on it\nImage: screen Home at 1.84x (724x1568 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-kestrel-work/ed462ab4-4b03-462e-bcad-f160d1c12165/tool-results/mcp-underpaint-blob-1797954684986-vf7xdd.png] [+1 image]

![seen 01-write.png](seen/01-write.png)

**assistant:** The structure works, but the design needs changes. Two orange blocks compete, the feather barring looks like train tracks, and "Add money" is cramped. I'll fix these along with the two errors.

**call mcp__underpaint__patch** `{"path": "kestrel.up", "ops": [{"op": "replace", "find": "    root.fill=$accent glyph.color=$onAccent label.color=$onAccent", "with": "    root.fill=$ink glyph.color=$bg label.color=$bg"}, {"op": "replace", "find": "    free plumage w=272 h=152\n      path f1 x=88 y=-20 w=220 h=190 d=\"M0 190 C70 170 160 110 220 0\" vw=220 vh=190 stroke=22,{feather}\n      path b1 x=88 y=-20 w=220 h=190 d=\"M0 190 C70 170 160 110 220 0\" vw=220 vh=190 stroke=22,{bar} dash=5,19\n      path f2 x=122 y=-4 w=220 h=190 d=\"M0 190 C70 170 160 110 220 0\" vw=220 vh=190 stroke=22,{feather}\n      path b2 x=122 y=-4 w=... (2175 chars)`

> **result** mcp__underpaint__patch: Patched kestrel.up:\n  replaced "root.fill=$accent glyph.color=$onAccent label.color=$onAc..."\n  replaced "free plumage w=272 h=152 path f1 x=88 y=-20 w=220 h=190 d..."\n  replaced "Action \"Add money\""\n  replaced "row all h=44 align=center role=link"\nHome 393x852: 0 errors, 0 warnings, no defects\n  fixed: D1 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component; D2 touch-target: link all is 41x44 px; touch targets need at least 44x44 px\nImage: screen Home at 1.84x (724x1568 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-kestrel-work/ed462ab4-4b03-462e-bcad-f160d1c12165/tool-results/mcp-underpaint-blob-1797954706138-lhk4sa.png] [+1 image]

![seen 02-patch.png](seen/02-patch.png)

**assistant:** The collision is down to one spot: a feather bar sits behind the "18" in the card amount. I'll move the wing right, then check both cards in full.

**call mcp__underpaint__patch** `{"path": "kestrel.up", "render": false, "ops": [{"op": "replace", "find": "path f1 pos=abs x=92", "with": "path f1 pos=abs x=136"}, {"op": "replace", "find": "path b1 pos=abs x=92", "with": "path b1 pos=abs x=136"}, {"op": "replace", "find": "path f2 pos=abs x=116", "with": "path f2 pos=abs x=160"}, {"op": "replace", "find": "path b2 pos=abs x=116", "with": "path b2 pos=abs x=160"}, {"op": "replace", "find": "path f3 pos=abs x=140", "with": "path f3 pos=abs x=184"}, {"op": "replace", "find": "path b3 pos=abs x=140", "with": "path b3 pos=abs x=184"}, {"op": "replace", "find": "path f4 pos=abs x... (726 chars)`

> **result** mcp__underpaint__patch: Patched kestrel.up:\n  replaced "path f1 pos=abs x=92"\n  replaced "path b1 pos=abs x=92"\n  replaced "path f2 pos=abs x=116"\n  replaced "path b2 pos=abs x=116"\n  replaced "path f3 pos=abs x=140"\n  replaced "path b3 pos=abs x=140"\n  replaced "path f4 pos=abs x=164"\n  replaced "path b4 pos=abs x=164"\nHome 393x852: 0 errors, 0 warnings, no defects\n

**call mcp__underpaint__render** `{"path": "kestrel.up", "out": "kestrel-home.png"}`

> **result** mcp__underpaint__render: Home 393x852: 0 errors, 0 warnings, no defects\nWrote the clean image (786x1704 px, no defect boxes) to kestrel-home.png.\nImage: screen Home at 1.84x (724x1568 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-kestrel-work/ed462ab4-4b03-462e-bcad-f160d1c12165/tool-results/mcp-underpaint-blob-1797954714056-8g9bv6.png] [+1 image]

![seen 03-render.png](seen/03-render.png)

**call mcp__underpaint__render** `{"path": "kestrel.up", "width": 620, "node": "Home/cards"}`

> **result** mcp__underpaint__render: Home 620x852: 0 errors, 0 warnings, no defects\nImage: Home/cards at 2.00x, box x=0 y=302 w=620 h=172.\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-kestrel-work/ed462ab4-4b03-462e-bcad-f160d1c12165/tool-results/mcp-underpaint-blob-1797954714695-itlsdp.png] [+1 image]

![seen 04-render.png](seen/04-render.png)

**call mcp__underpaint__check** `{"path": "kestrel.up", "width": 375}`

> **result** mcp__underpaint__check: Home 375x852: 0 errors, 0 warnings, no defects\n

**call mcp__underpaint__canvas** `{"path": "kestrel.up"}`

> **result** mcp__underpaint__canvas: Started the editor: http://127.0.0.1:60795/?file=kestrel.up\nOpen this URL in a browser to see and edit the file live. The server runs in the background and stops by itself after 2 hours without visitors.

**assistant:** The Kestrel home screen is ready: a dark iPhone screen at 393 × 852. The layout and accessibility check finds no defects at that width or at 375.

**Open it live:** http://127.0.0.1:60795/?file=kestrel.up (edits there save to the same file)

- **Look:** The colours come from the bird: a slate near-black background, with one copper accent on the Everyday card and the active tab. Both cards carry a wing pattern with the kestrel's dark bars, so they look like Kestrel's own without needing a logo.
- **Balance:** £48,214.60 is by far the largest thing on the screen, with the pence dimmed and December's change underneath. The two card balances add up to it exactly.
- **Quick actions:** Send, Request, Exchange and Top up. Send is solid white because I assumed it's the most used, and so it doesn't compete with the copper card.
- **Cards:** Everyday is shown in full, and Reserve is cut off at the screen edge to show that the row swipes.
- **Recent transactions:** There are four, each with an icon, a time and an amount. Only money coming in is green.

The name on the card, merchants, amounts and profile photo are all placeholders. I also chose pounds and the four tabs (Home, Payments, Savings, Insights), so change those if they don't match your product.

Files are in the current folder:
- kestrel.up
- kestrel-home.png
