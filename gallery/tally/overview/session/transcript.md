# tally / overview

Prompt: Design the overview dashboard of Tally, a subscription revenue analytics SaaS.

Model claude-opus-5-6 · Claude Code 2.1.355 · wall 100 s · turns 10 · tool calls 9 (canvas 1, guide 4, patch 1, render 2, write 1) · tool errors 0 · cost $0.565
Tokens: input 10, cache write 36967, cache read 118746, output 12258
**call mcp__underpaint__guide** `{}`

> **result** mcp__underpaint__guide: # underpaint screen format (for agents)\n\nWrite a screen as an indented `.up` file, then run `underpaint check file.up --json` (or the MCP `check` tool).\nFix every `error`, re-check, repeat. Each defect has a node `path`, a source `line`, a `rect`, a `message` and a `fix`.\nRender it (`underpaint render file.up -o shot.png --scale 2`) and look at the picture before you call it done.\n\n## File shape\n\n```\ntokens                                  // optional: name value, used as $name\n  bg #F7F7F8\n  ink #0B0B0F\n  muted #5D5D66\n  accent #2457D6\n  title 28/34/700                       // type style: size/line-height/weight\n  body 16/24\n\ncomponent Row title="Title" detail="" icon="circle"   // params with defaults\n  row root w=fill h=64 gap=12 align=center role=button\n    row tile w=40 h=40 radius=12 fill=#EDEDF0 align=center justify=center\n      icon glyph "{icon}" size=20 color=$ink\n    col body grow=1 gap=2\n      text name "{title}" style=$body weight=500 color=$ink\n      text sub "{detail}" size=13 lh=18 color=$muted\n\nscreen Settings w=393 h=852 fill=$bg    // one file may hold several screens\n  col page w=fill h=fill px=20 gap=8\n    text heading "Settings" sty... (12745 chars)

**call mcp__underpaint__guide** `{"topic": "reference"}`

> **result** mcp__underpaint__guide: # The `.up` format, version 2 (contract)\n\nThis is the reference every part of Underpaint builds against: the parser and printer, the editor, the\nexporters, the checker, the built-in kit and the agent guide. It extends the version 1 format (the\n`tests/corpus-*` screens must keep parsing and keep their meaning). The agent guide (`AGENTS.md`, printed by\n`underpaint guide`) is a shorter teaching version of this file.\n\nA document is a text file. Indentation is two spaces. `//` starts a comment. A line is\n\n```\nkind [name] ["content"] key=value key="value with spaces" ...\n```\n\nValues never contain spaces unless quoted (spaces inside `{...}` expressions are fine). Numbers are pixels; a\n`px`, `pt`, `dp` or `sp` suffix is accepted and ignored. Lists inside a value use `,`; several paints or effects in one\nvalue are separated by `;`.\n\n## 1. Top-level blocks\n\n```\nuse "kit.up"                       // import tokens, styles and components (path relative to this file)\nuse "underpaint:kit"               // the built-in kit (section 9)\n\ntokens modes=light,dark            // modes are optional; without them each token has one value\n  bg        #FFFFFF  #0B0B0C       // one va... (19223 chars)

**call mcp__underpaint__guide** `{"topic": "taste"}`

> **result** mcp__underpaint__guide: # Taste: the rules the showcase was judged by\n\nA screen passes `check` when nothing overflows and every label can be read. That makes it correct, not good.\nThese rules are what separates the showcase screens (`kit/showcase/*.up`) from a bland first draft. Read them\nbefore you write, and walk the checklist at the end before you call a screen done.\n\n## Start from a reference, not from a blank file\n\nPick the product your screen should feel like and name it in your head: Revolut or Monzo for money, Apple Music\nor Spotify for players, Airbnb for listings, Linear or Vercel for developer tools, Stripe for dashboards, Things\nfor to-do lists, Oura for health. Borrow its structure: what is biggest, where the actions sit, how dense the\nlists are. Do not borrow its logo or name.\n\n## Hierarchy: one big thing\n\n- Every screen has exactly one element that is clearly the largest: a balance, a cover, a title, a hero photo.\n  Make it big (40 to 72 px numbers, 33 to 57 px display titles) and give it room.\n- Then two or three steps down: a headline (19 to 23 px), body (16 px), footnotes and captions (13 and 11 px).\n  Steps are about 1.2x apart. Anything between steps reads as a mistak... (6053 chars)

**call mcp__underpaint__guide** `{"topic": "patterns"}`

> **result** mcp__underpaint__guide: # Screen patterns\n\nEach pattern names the screen it was taken from in `kit/showcase/`. Open that file for the full source; the\nskeletons below show the structure and the numbers that matter.\n\n## Phone home with a hero number (fintech, health): `01-wallet`, `06-sleep`\n\n```\nuse "underpaint:kit/onyx"\n\nscreen Wallet w=393 h=852 mode=dark fill=$bg clip=true\n  image glow "art:aura/7" w=393 h=480 pos=abs x=0 y=0 colors="#050506,#22301A,#3C5A12,#0F2B24,#6E8F1E" alt=""\n  rect fade w=393 h=220 pos=abs x=0 y=260 fill=linear(180,#05050600,#050506)\n  col page w=fill h=fill\n    StatusBar\n    row top w=fill px=20 gap=12 align=center            // avatar, search, two glass icon buttons\n    col balance w=fill pt=16 pb=16 gap=4 align=center   // overline label, numeral, accounts pill\n    row actions w=fill px=28 justify=between            // 4 round actions with captions under them\n    row pots w=fill px=16 pt=20 gap=12                  // two small cards side by side\n    col activity w=fill px=16 pt=12                     // one card: SectionHeader + 3 ListRows\n    spacer\n    TabBar\n```\n\n- The hero number uses `style=numeral` and sits on generated art faded into the backgrou... (5255 chars)

**call mcp__underpaint__write** `{"path": "tally.up"}`

```
tokens
  bg #F1F3F8
  surface #FFFFFF
  ink #10142A
  muted #565C70
  line #E2E5EE
  hover #E3E7F2
  accent #2743E3
  loss #C2410C
  total #C5CBDC

styles
  hero font="Geist" size=60 lh=64 weight=600 tracking=-2.6 color=$ink tabular=true
  stat font="Geist" size=24 lh=32 weight=600 tracking=-0.5 color=$ink tabular=true
  head font="Geist" size=16 lh=24 weight=600 tracking=-0.1 color=$ink
  body font="Geist" size=14 lh=20 color=$muted
  strong font="Geist" size=14 lh=20 weight=500 color=$ink tabular=true
  small font="Geist" size=12 lh=16 color=$muted tabular=true
  card fill=$surface radius=12 pad=24

component Nav label="Overview" icon="house" active=false|true
  row root w=fill h=36 px=12 gap=12 radius=8 align=center role=link
    icon glyph "{icon}" size=18 color=$muted
    text name "{label}" style=strong color=$muted
  when active=true
    root.fill=$hover glyph.color=$accent name.color=$ink

component Step label="New" value="+$0" x=0 y=0 h=10 ly=0 tone=$accent ink=$accent
  free root w=100 h=292 pos=abs x={x} y=0 overlap=ok
    rect bar x=14 y={y} w=72 h={h} radius=4 fill={tone}
    text amount "{value}" x=0 y={ly} w=100 align=center style=strong color={ink}
    text name "{label}" x=0 y=272 w=100 align=center style=small

component Link x=0 y=0
  rect root pos=abs x={x} y={y} w=28 h=1 fill=$muted opacity=0.5

component Kpi label="ARR" value="$0" was="Nov"
  col root w=fill gap=4
    text label "{label}" style=body
    text value "{value}" style=stat
    text was "{was}" style=small

component Cell value="100%" fill=$accent ink=#FFFFFF
  row root w=fill h=36 radius=4 fill={fill} align=center justify=center
    text pct "{value}" style=strong color={ink}

component Cohort month="Jun" mrr="$0"
  row root w=fill gap=4 align=center
    row lead w=132 gap=8 align=center
      text month "{month}" style=strong w=36
      text mrr "{mrr}" style=small
    slot

component Risk title="Failed payments" detail="" amount="$0" icon="credit-card"
  row root w=fill h=60 gap=12 align=center role=link
    icon glyph "{icon}" size=20 color=$muted
    col words w=fill
      text title "{title}" style=strong
      text detail "{detail}" style=small
    text amount "{amount}" style=strong
    icon go "chevron-right" size=16 color=$muted

component Move customer="" kind="New" plan="" date="" amount="" icon="arrow-up-right" tone=$accent
  row root w=fill h=48 gap=16 align=center stroke=1,$line sides=top
    text customer "{customer}" style=strong w=fill
    row type w=132 gap=8 align=center
      icon glyph "{icon}" size=16 color={tone}
      text kind "{kind}" style=body
    text plan "{plan}" style=body w=164
    text date "{date}" style=body w=56
    text amount "{amount}" style=strong w=80 align=right color={tone}

component Plan name="" customers="" mrr="" share="10%" pct=""
  col root w=fill gap=8
    row top w=fill gap=8 align=baseline
      text name "{name}" style=strong
      text customers "{customers}" style=small w=fill
      text mrr "{mrr}" style=strong
      text pct "{pct}" style=small w=40 align=right
    row track w=fill h=8 radius=4 fill=$bg clip=true
      rect bar w={share} h=8 radius=4 fill=$accent

screen Overview w=1440 h=hug fill=$bg
  row app w=fill align=stretch
    col sidebar w=224 px=12 py=24 gap=24
      row brand w=fill px=12 gap=12 align=center
        path mark d="M3 2 L3 22 M9 2 L9 22 M15 2 L15 22 M21 2 L21 22 M0 18 L24 6" w=24 h=24 vw=24 vh=24 stroke=2.5,$accent,center cap=round
        text name "Tally" font="Geist" size=24 lh=32 weight=600 tracking=-0.7 color=$ink
      col nav w=fill gap=4
        Nav "Overview" icon="layout-dashboard" active=true
        Nav "Revenue" icon="chart-column"
        Nav "Customers" icon="users"
        Nav "Retention" icon="repeat"
        Nav "Forecast" icon="trending-up"
        Nav "Reports" icon="file-text"
      spacer
      col foot w=fill gap=4
        Nav "Data sources" icon="plug"
        Nav "Settings" icon="settings"
        row user w=fill px=12 pt=16 gap=12 align=center
          image avatar "lib:portrait-04" w=32 h=32 radius=full fit=cover alt="Ines Duarte"
          col who w=fill
            text person "Ines Duarte" style=strong
            text org "Fieldnote" style=small
    col main grow=1 pl=8 pr=32 pt=24 pb=32 gap=16
      row header w=fill h=40 gap=8 align=center
        text title "Overview" style=stat
        text sync "Stripe synced 4 min ago" style=body pl=8
        spacer
        row range h=40 px=12 gap=8 radius=8 fill=$surface align=center role=button
          icon cal "calendar" size=16 color=$muted
          text when "Dec 1 – 22, 2026" style=strong
          icon down "chevron-down" size=16 color=$muted
        row filter h=40 px=12 gap=8 radius=8 fill=$surface align=center role=button
          icon f "list-filter" size=16 color=$muted
          text seg "All customers" style=strong
        row share h=40 px=16 gap=8 radius=8 fill=$accent align=center role=button
          text label "Share report" style=strong color=#FFFFFF
      row hero w=fill gap=40 align=stretch style=card
        col mrr w=304
          text label "Monthly recurring revenue" style=head
          text value "$432,320" style=hero
          text delta "+$19,940" style=strong color=$accent
            span " since Dec 1, up 4.8%" color=$muted weight=400
          spacer
          chart year kind=area data="289.4,298.1,305.6,316.9,323.4,334.8,345.2,351.9,363.7,374.5,391.6,412.4,432.3" min=260 w=fill h=88 color=$accent sw=2
          row ends w=fill pt=8 justify=between
            text from "Dec 2025, $289.4K" style=small
            text to "Up 49.4% in a year" style=small
        free bridge w=760 h=292 overlap=ok ignore=off-grid,scale
          text a450 "$450K" x=0 y=16 w=48 style=small
          text a425 "$425K" x=0 y=136 w=48 style=small
          text a400 "$400K" x=0 y=256 w=48 style=small
          rect g450 x=48 y=24 w=712 h=1 fill=$line
          rect g425 x=48 y=144 w=712 h=1 fill=$line
          rect g400 x=48 y=264 w=712 h=1 fill=$total
          Link x=140 y=205
          Link x=240 y=115
          Link x=340 y=58
          Link x=440 y=48
          Link x=540 y=68
          Link x=640 y=109
          Step "Dec 1" value="$412,380" x=54 y=205 h=59 ly=181 tone=$total ink=$ink
          Step "New" value="+$18,640" x=154 y=115 h=90 ly=91
          Step "Expansion" value="+$11,920" x=254 y=58 h=57 ly=34
          Step "Reactivation" value="+$2,150" x=354 y=48 h=10 ly=26
          Step "Contraction" value="−$4,310" x=454 y=48 h=20 ly=72 tone=$loss ink=$loss
          Step "Churn" value="−$8,460" x=554 y=68 h=41 ly=113 tone=$loss ink=$loss
          Step "Today" value="$432,320" x=654 y=109 h=155 ly=85 tone=$ink ink=$ink
      row kpis w=fill gap=24 style=card
        Kpi "Annual run rate" value="$5.19M" was="$4.95M in November"
        Kpi "Net revenue retention" value="109.4%" was="108.6% in November"
        Kpi "Revenue churn" value="2.1%" was="2.4% in November"
        Kpi "Revenue per customer" value="$131.64" was="$129.72 in November"
        Kpi "Paying customers" value="3,284" was="3,179 in November"
      row mid w=fill gap=16 align=stretch
        col cohorts w=fill gap=16 style=card
          col intro w=fill gap=4
            text title "Revenue kept by signup month" style=head
            text note "September lost 9% in its first month. Other cohorts lost 3–5%." style=body
          col table w=fill gap=4
            row cols w=fill gap=4
              text c "Signed up" style=small w=132
              text m0 "Start" style=small w=fill align=center
              text m1 "Month 1" style=small w=fill align=center
              text m2 "Month 2" style=small w=fill align=center
              text m3 "Month 3" style=small w=fill align=center
              text m4 "Month 4" style=small w=fill align=center
              text m5 "Month 5" style=small w=fill align=center
              text m6 "Month 6" style=small w=fill align=center
            Cohort "Jun" mrr="$14,210"
              Cell "100%"
              Cell "96%" fill=#4860E9
              Cell "93%" fill=#A9B6F7 ink=$ink
              Cell "91%" fill=#A9B6F7 ink=$ink
              Cell "89%" fill=#CBD3FB ink=$ink
              Cell "88%" fill=#CBD3FB ink=$ink
              Cell "87%" fill=#E6EAFD ink=$ink
            Cohort "Jul" mrr="$12,870"
              Cell "100%"
              Cell "95%" fill=#4860E9
              Cell "92%" fill=#A9B6F7 ink=$ink
              Cell "90%" fill=#CBD3FB ink=$ink
              Cell "88%" fill=#CBD3FB ink=$ink
              Cell "86%" fill=#E6EAFD ink=$ink
              Cell "" fill=transparent
            Cohort "Aug" mrr="$15,640"
              Cell "100%"
              Cell "97%" fill=#4860E9
              Cell "95%" fill=#4860E9
              Cell "93%" fill=#A9B6F7 ink=$ink
              Cell "92%" fill=#A9B6F7 ink=$ink
              Cell "" fill=transparent
              Cell "" fill=transparent
            Cohort "Sep" mrr="$16,320"
              Cell "100%"
              Cell "91%" fill=#A9B6F7 ink=$ink root.stroke=2,$loss
              Cell "87%" fill=#E6EAFD ink=$ink
              Cell "85%" fill=#E6EAFD ink=$ink
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
            Cohort "Oct" mrr="$17,450"
              Cell "100%"
              Cell "97%" fill=#4860E9
              Cell "95%" fill=#4860E9
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
            Cohort "Nov" mrr="$19,080"
              Cell "100%"
              Cell "97%" fill=#4860E9
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
              Cell "" fill=transparent
        col risk w=376 gap=16 style=card
          col intro w=fill gap=4
            text title "$14,180 at risk this month" style=head
            text note "Revenue you can still save before Dec 31." style=body
          col list w=fill
            Risk "Failed payments" detail="23 customers, retry due" amount="$6,240" icon="credit-card"
            Risk "Renewals with low usage" detail="5 customers, first on Dec 27" amount="$5,980" icon="calendar-clock"
            Risk "Cards about to expire" detail="41 customers" amount="$1,960" icon="triangle-alert"
          spacer
          row retry w=fill h=40 radius=8 fill=$bg align=center justify=center role=button
            text label "Retry failed payments" style=strong
      row low w=fill gap=16 align=stretch
        col moves w=fill gap=12 style=card
          row intro w=fill justify=between align=center
            text title "Largest changes in the last 7 days" style=head
            row all h=24 align=center role=link
              text label "View all" style=strong color=$accent
          col rows w=fill
            Move "Harbor & Pine" kind="New" plan="Enterprise" date="Dec 21" amount="+$2,480"
            Move "Lumen Freight" kind="Expansion" plan="Team to Business" date="Dec 18" amount="+$1,140"
            Move "Oakline Studio" kind="Churn" plan="Business" date="Dec 19" amount="−$890" icon="arrow-down-right" tone=$loss
            Move "Fennel Health" kind="Reactivation" plan="Business" date="Dec 17" amount="+$420"
            Move "Brightwater Labs" kind="Contraction" plan="Business to Team" date="Dec 16" amount="−$360" icon="arrow-down-right" tone=$loss
        col plans w=376 gap=20 style=card
          text title "Revenue by plan" style=head
          Plan "Team" customers="1,034 customers" mrr="$139,590" share=32.3% pct="32.3%"
          Plan "Enterprise" customers="52 customers" mrr="$128,900" share=29.8% pct="29.8%"
          Plan "Business" customers="286 customers" mrr="$108,390" share=25.1% pct="25.1%"
          Plan "Starter" customers="1,912 customers" mrr="$55,440" share=12.8% pct="12.8%"

```

> **result** mcp__underpaint__write: Wrote tally.up (247 lines, 1 screen).\nOverview 1440x1316: 9 errors, 1 warning\n  D1 error syntax at Overview/app/main/header/sync (line 108): text has no padding; put it in a row with pad (or px/py) instead\n  D2 error syntax at Overview/app/main/hero/bridge (line 130): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D3 error syntax at Overview/app/main/hero/bridge/Step[1] (line 143): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D4 error syntax at Overview/app/main/hero/bridge/Step[2] (line 144): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D5 error syntax at Overview/app/main/hero/bridge/Step[3] (line 145): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D6 error syntax at Overview/app/main/hero/bridge/Step[4] (line 146): unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component\n  D7 error syntax at Overview/app/main/hero/bridge/Step[5] (line 147): unknown node kind `free`; use screen, row, col, stack, frame, r... (2163 chars) [+1 image]

![seen 01-write.png](seen/01-write.png)

**call mcp__underpaint__patch** `{"path": "tally.up", "ops": [{"op": "replace", "find": "  free root w=100 h=292 pos=abs", "with": "  frame root w=100 h=292 pos=abs"}, {"op": "replace", "find": "    rect bar x=14 y", "with": "    rect bar pos=abs x=14 y"}, {"op": "replace", "find": "    text amount \"{value}\" x=0", "with": "    text amount \"{value}\" pos=abs x=0"}, {"op": "replace", "find": "    text name \"{label}\" x=0", "with": "    text name \"{label}\" pos=abs x=0"}, {"op": "replace", "find": "        free bridge", "with": "        frame bridge"}, {"op": "replace", "find": "\"$450K\" x", "with": "\"$450K\" pos=abs x"},... (1475 chars)`

> **result** mcp__underpaint__patch: Patched tally.up:\n  replaced "free root w=100 h=292 pos=abs"\n  replaced "rect bar x=14 y"\n  replaced "text amount \"{value}\" x=0"\n  replaced "text name \"{label}\" x=0"\n  replaced "free bridge"\n  replaced "\"$450K\" x"\n  replaced "\"$425K\" x"\n  replaced "\"$400K\" x"\n  replaced "rect g450 x"\n  replaced "rect g425 x"\n  replaced "rect g400 x"\n  replaced "text title \"Overview\" style=stat text sync \"Stripe synced..."\n  replaced "row hero w=fill gap=40 align=stretch"\n  replaced "col mrr w=304"\nOverview 1440x1316: 0 errors, 0 warnings, no defects\n  fixed: D1 syntax: text has no padding; put it in a row with pad (or px/py) instead; D2 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component; D3 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component; D4 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component; D5 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, icon or a Component; D6 syntax: unknown node kind `free`; use screen, row, col, stack, frame, rect, text, image, ic... (2048 chars) [+1 image]

![seen 02-patch.png](seen/02-patch.png)

**call mcp__underpaint__render** `{"path": "tally.up", "node": "Overview/app/main/hero"}`

> **result** mcp__underpaint__render: Overview 1440x1316: 0 errors, 0 warnings, no defects\nImage: Overview/app/main/hero at 1.28x, box x=232 y=80 w=1176 h=340.\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-tally-work/5276268a-9682-43df-9e6f-bd955a6b9241/tool-results/mcp-underpaint-blob-1797955906126-jpgckf.png] [+1 image]

![seen 03-render.png](seen/03-render.png)

**call mcp__underpaint__render** `{"path": "tally.up", "out": "tally-overview.png"}`

> **result** mcp__underpaint__render: Overview 1440x1316: 0 errors, 0 warnings, no defects\nWrote the clean image (2880x2632 px, no defect boxes) to tally-overview.png.\nImage: screen Overview at 0.77x (1109x1014 px), scaled down to fit; render one screen or a node for detail.\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-tally-work/5276268a-9682-43df-9e6f-bd955a6b9241/tool-results/mcp-underpaint-blob-1797955906687-43g64j.png] [+1 image]

![seen 04-render.png](seen/04-render.png)

**call mcp__underpaint__canvas** `{"path": "tally.up"}`

> **result** mcp__underpaint__canvas: Started the editor: http://127.0.0.1:62418/?file=tally.up\nOpen this URL in a browser to see and edit the file live. The server runs in the background and stops by itself after 2 hours without visitors.

**assistant:** The Tally overview dashboard is designed as one light-mode desktop screen, 1440 px wide. Underpaint's checker reports no layout or accessibility defects. You can [open it in the live editor](http://127.0.0.1:62418/?file=tally.up), where any edits save to the same file.

**What's on the screen**
- **Monthly recurring revenue:** this is the main element, at $432,320. A chart beside it shows how the month got there, from the Dec 1 total through new, expansion, reactivation, contraction and churn to today. A 12-month trend sits under the number.
- **Key figures:** annual run rate, net revenue retention, revenue churn, revenue per customer and paying customers. Each shows its November value for comparison.
- **Revenue kept by signup month:** a retention grid with the takeaway written above it. September's unusual 9% first-month loss is outlined.
- **At risk this month:** $14,180 from failed payments, low-usage renewals and expiring cards, with a button to retry failed payments.
- **Largest changes and revenue by plan:** the biggest customer changes in the last 7 days, and how revenue splits across the four plans.

**Design choices**
- **Colour:** cobalt means revenue gained and burnt orange means revenue lost, instead of the usual green and red. This is easier to read with red-green colour blindness, and plus and minus signs repeat the meaning.
- **Logo:** five tally strokes, as a placeholder until you have a real one.

**Before you build from it**
- All companies, people and figures are invented sample data. The totals do add up across the sections.
- The revenue chart's axis starts at $400K so the monthly changes are visible. That makes the Dec 1 and Today bars look further apart than they really are.
- The layout is only designed for 1440 px. The revenue chart has a fixed width, so smaller laptops, tablets and phones need their own version.

Files are in /tmp/underpaint-sessions/tally/work:
- tally.up
- tally-overview.png
