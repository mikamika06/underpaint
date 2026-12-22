# hum / now-playing

Prompt: Design the now-playing screen of Hum, a music player.

Model claude-opus-5-6 · Claude Code 2.1.355 · wall 54 s · turns 15 · tool calls 14 (canvas 1, check 2, guide 3, icons 3, images 1, patch 1, render 2, write 1) · tool errors 0 · cost $0.416
Tokens: input 10, cache write 34681, cache read 88073, output 6037
**call mcp__underpaint__guide** `{}`

> **result** mcp__underpaint__guide: # underpaint screen format (for agents)\n\nWrite a screen as an indented `.up` file, then run `underpaint check file.up --json` (or the MCP `check` tool).\nFix every `error`, re-check, repeat. Each defect has a node `path`, a source `line`, a `rect`, a `message` and a `fix`.\nRender it (`underpaint render file.up -o shot.png --scale 2`) and look at the picture before you call it done.\n\n## File shape\n\n```\ntokens                                  // optional: name value, used as $name\n  bg #F7F7F8\n  ink #0B0B0F\n  muted #5D5D66\n  accent #2457D6\n  title 28/34/700                       // type style: size/line-height/weight\n  body 16/24\n\ncomponent Row title="Title" detail="" icon="circle"   // params with defaults\n  row root w=fill h=64 gap=12 align=center role=button\n    row tile w=40 h=40 radius=12 fill=#EDEDF0 align=center justify=center\n      icon glyph "{icon}" size=20 color=$ink\n    col body grow=1 gap=2\n      text name "{title}" style=$body weight=500 color=$ink\n      text sub "{detail}" size=13 lh=18 color=$muted\n\nscreen Settings w=393 h=852 fill=$bg    // one file may hold several screens\n  col page w=fill h=fill px=20 gap=8\n    text heading "Settings" sty... (12745 chars)

**call mcp__underpaint__guide** `{"topic": "taste"}`

> **result** mcp__underpaint__guide: # Taste: the rules the showcase was judged by\n\nA screen passes `check` when nothing overflows and every label can be read. That makes it correct, not good.\nThese rules are what separates the showcase screens (`kit/showcase/*.up`) from a bland first draft. Read them\nbefore you write, and walk the checklist at the end before you call a screen done.\n\n## Start from a reference, not from a blank file\n\nPick the product your screen should feel like and name it in your head: Revolut or Monzo for money, Apple Music\nor Spotify for players, Airbnb for listings, Linear or Vercel for developer tools, Stripe for dashboards, Things\nfor to-do lists, Oura for health. Borrow its structure: what is biggest, where the actions sit, how dense the\nlists are. Do not borrow its logo or name.\n\n## Hierarchy: one big thing\n\n- Every screen has exactly one element that is clearly the largest: a balance, a cover, a title, a hero photo.\n  Make it big (40 to 72 px numbers, 33 to 57 px display titles) and give it room.\n- Then two or three steps down: a headline (19 to 23 px), body (16 px), footnotes and captions (13 and 11 px).\n  Steps are about 1.2x apart. Anything between steps reads as a mistak... (6053 chars)

**call mcp__underpaint__images** `{"query": "music"}`

> **result** mcp__underpaint__images: lib:album-01  800x800  Swirling iridescent liquid in cobalt, violet and gold  (album, cover, music, electronic, ambient, blue, purple, liquid, abstract)\nlib:album-02  800x800  A lone figure walking through a wheat field at dusk  (album, cover, music, folk, indie, field, sunset, film, warm)\nlib:album-03  800x800  Mid-century collage of an ochre circle, a cobalt half-moon and black bars  (album, cover, music, jazz, collage, geometric, modernist)\nlib:album-04  800x800  Hooded figure from behind in red neon haze  (album, cover, music, hip-hop, rap, red, neon, dark, smoke)\nlib:album-05  800x800  Marble sculpture face in profile against black  (album, cover, music, classical, marble, statue, dark)\nlib:album-06  800x800  Glossy candy-coloured 3D shapes on peach  (album, cover, music, pop, pastel, 3d, playful, pink)\nlib:album-07  800x800  Brutalist concrete building in black and white  (album, cover, music, techno, electronic, architecture, monochrome)\nlib:album-08  800x800  Risograph illustration of a cat asleep on a rainy night window sill  (album, cover, music, lofi, chill, illustration, cat, night)\nlib:album-09  800x800  Concert crowd with raised hands under orange stage lights... (1385 chars)

**call mcp__underpaint__guide** `{"topic": "reference"}`

> **result** mcp__underpaint__guide: # The `.up` format, version 2 (contract)\n\nThis is the reference every part of Underpaint builds against: the parser and printer, the editor, the\nexporters, the checker, the built-in kit and the agent guide. It extends the version 1 format (the\n`tests/corpus-*` screens must keep parsing and keep their meaning). The agent guide (`AGENTS.md`, printed by\n`underpaint guide`) is a shorter teaching version of this file.\n\nA document is a text file. Indentation is two spaces. `//` starts a comment. A line is\n\n```\nkind [name] ["content"] key=value key="value with spaces" ...\n```\n\nValues never contain spaces unless quoted (spaces inside `{...}` expressions are fine). Numbers are pixels; a\n`px`, `pt`, `dp` or `sp` suffix is accepted and ignored. Lists inside a value use `,`; several paints or effects in one\nvalue are separated by `;`.\n\n## 1. Top-level blocks\n\n```\nuse "kit.up"                       // import tokens, styles and components (path relative to this file)\nuse "underpaint:kit"               // the built-in kit (section 9)\n\ntokens modes=light,dark            // modes are optional; without them each token has one value\n  bg        #FFFFFF  #0B0B0C       // one va... (19223 chars)

**assistant:** I'll look at the candidate covers first, since the artwork will set the palette.

**call mcp__underpaint__render** `{"text": "screen A w=1240 h=420 fill=#111111\n  row r gap=8 pad=8\n    image \"lib:album-08\" w=400 h=400 alt=\"a\"\n    image \"lib:album-03\" w=400 h=400 alt=\"b\"\n    image \"lib:album-02\" w=400 h=400 alt=\"c\"\n", "overlay": false}`

> **result** mcp__underpaint__render: A 1240x420: 0 errors, 0 warnings, no defects\nImage: screen A at 1.26x (1563x530 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-hum-work/7bb50481-1b39-40ed-8a79-24eefbdc44af/tool-results/mcp-underpaint-blob-1797954644609-ku6e3o.png] [+1 image]

![seen 01-render.png](seen/01-render.png)

**call mcp__underpaint__icons** `{"query": "ph:queue"}`

> **result** mcp__underpaint__icons: ph:queue (music audio playlist)\nph:playlist (music audio queue)

**call mcp__underpaint__icons** `{"query": "ph:skip"}`

> **result** mcp__underpaint__icons: ph:skip-back (music audio seek)\nph:skip-forward (music audio seek)\nph:skip-back-circle (music audio seek)\nph:skip-forward-circle (music audio seek)\nph:rewind (music audio seek)\nph:fast-forward (audio music seek)\nph:rewind-circle (music audio seek)\nph:fast-forward-circle (audio music seek)

**call mcp__underpaint__icons** `{"query": "ph:headphones"}`

> **result** mcp__underpaint__icons: ph:headphones (music audio listening)\nph:headset (music audio listening)

_thinking:_ I've picked the cat-on-a-windowsill print, and I'm wiring the screen to the night teal and lamp coral palette and the scrubber to a signature string that hums where you've listened.\n\n

**call mcp__underpaint__write** `{"path": "hum.up"}`

```
tokens
  // sampled from the cover print: night window, paper, lamp
  night #10303B
  paper #F6ECDD
  mist #A9C0C3
  rail #5F838B
  lamp #F58A72

component Control icon="ph:queue" label="Control" size=24 tint=$paper
  row root w=48 h=48 align=center justify=center role=button label="{label}"
    icon glyph "{icon}" size={size} color={tint}

screen NowPlaying w=393 h=852 fill=$night
  col page w=fill h=fill
    row status w=fill h=54 pl=32 pr=28 pt=12 align=center justify=between
      text time "9:41" font="DM Sans" size=16 lh=20 weight=600 color=$paper
      row signals gap=4 align=center
        icon "ph:cell-signal-full-fill" size=18 color=$paper
        icon "ph:wifi-high-fill" size=18 color=$paper
        icon "ph:battery-full-fill" size=24 color=$paper
    row header w=fill h=48 px=8 align=center justify=between
      Control close icon="ph:caret-down" label="Close player"
      text album "Rain Check" font="DM Sans" size=14 lh=20 weight=500 color=$mist
      Control more icon="ph:dots-three" label="More options"
    col body w=fill px=20 pt=8
      image cover "lib:album-08" w=fill aspect=1:1 radius=4 fit=cover alt="Rain Check album cover: a cat asleep on a rainy night windowsill beside a desk lamp"
      row heading w=fill pt=24 gap=12 align=center
        col names grow=1 gap=4
          text title "Windowsill" font="DM Sans" size=32 lh=36 weight=600 tracking=-0.8 color=$paper
          text artist "Small Hours Club" font="DM Sans" size=16 lh=24 color=$mist
        row like w=48 h=48 align=center justify=end role=button label="Remove from liked songs"
          icon glyph "ph:heart-fill" size=28 color=$lamp
      col progress w=fill pt=12
        row scrubber w=fill h=44 align=center role=slider label="Seek, 1 minute 33 of 3 minutes 48"
          path hum d="M0 12 Q4 10 8 12 Q12 16 16 12 Q20 5 24 12 Q28 22 32 12 Q36 -1 40 12 Q44 27 48 12 Q52 -4 56 12 Q60 26 64 12 Q68 1 72 12 Q76 20 80 12 Q84 5 88 12 Q92 21 96 12 Q100 0 104 12 Q108 27 112 12 Q116 -5 120 12 Q124 26 128 12 Q132 3 136 12 Q140 16 144 12" vw=144 vh=24 w=144 h=24 stroke=2.5,$lamp,center cap=round join=round
          rect playhead w=4 h=24 radius=full fill=$paper
          rect still h=2 grow=1 radius=full fill=$rail
        row times w=fill justify=between
          text elapsed "1:33" font="DM Sans" size=14 lh=20 weight=500 tabular=true color=$mist
          text remaining "−2:15" font="DM Sans" size=14 lh=20 weight=500 tabular=true color=$mist
    row transport w=fill px=8 pt=12 align=center justify=between
      Control shuffle icon="ph:shuffle" label="Shuffle, off" tint=$mist
      Control previous icon="ph:skip-back-fill" label="Previous song" size=32
      row pause w=76 h=76 radius=full fill=$lamp align=center justify=center role=button label="Pause"
        icon glyph "ph:pause-fill" size=36 color=$night
      Control next icon="ph:skip-forward-fill" label="Next song" size=32
      Control repeat icon="ph:repeat" label="Repeat, off" tint=$mist
    row extras w=fill px=8 pt=12 align=center justify=between
      row output h=48 px=12 gap=8 align=center role=button label="Playing on Kitchen speaker, change output"
        icon glyph "ph:speaker-hifi" size=24 color=$mist
        text device "Kitchen" font="DM Sans" size=14 lh=20 weight=500 color=$mist
      row links align=center
        Control lyrics icon="ph:quotes" label="Lyrics" tint=$mist
        Control queue icon="ph:queue" label="Up next" tint=$mist
  rect homebar pos=abs x=129 y=839 w=135 h=5 radius=full fill=$paper ignore=safe-area,off-grid

```

> **result** mcp__underpaint__write: Wrote hum.up (55 lines, 1 screen).\nNowPlaying 393x852: 0 errors, 0 warnings, no defects\nImage: screen NowPlaying at 1.84x (724x1568 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-hum-work/7bb50481-1b39-40ed-8a79-24eefbdc44af/tool-results/mcp-underpaint-blob-1797954680316-kaugut.png] [+1 image]

![seen 02-write.png](seen/02-write.png)

**assistant:** The concept holds up. The lower half is a little tight while there's slack at the bottom, so I'll spread that space out and then test other phone widths.

**call mcp__underpaint__patch** `{"path": "hum.up", "ops": [{"op": "set", "path": "NowPlaying/page/body/progress", "props": {"pt": 16}}, {"op": "set", "path": "NowPlaying/page/transport", "props": {"pt": 20}}, {"op": "set", "path": "NowPlaying/page/extras", "props": {"pt": 20}}]}`

> **result** mcp__underpaint__patch: Patched hum.up:\n  set: changed NowPlaying/page/body/progress\n  set: changed NowPlaying/page/transport\n  set: changed NowPlaying/page/extras\nNowPlaying 393x852: 0 errors, 0 warnings, no defects\nImage: screen NowPlaying at 1.84x (724x1568 px).\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-hum-work/7bb50481-1b39-40ed-8a79-24eefbdc44af/tool-results/mcp-underpaint-blob-1797954684722-e5d0qc.png] [+1 image]

![seen 03-patch.png](seen/03-patch.png)

**call mcp__underpaint__check** `{"path": "hum.up", "width": 375}`

> **result** mcp__underpaint__check: NowPlaying 375x852: 0 errors, 0 warnings, no defects\n

**call mcp__underpaint__check** `{"path": "hum.up", "width": 402}`

> **result** mcp__underpaint__check: NowPlaying 402x852: 0 errors, 0 warnings, no defects\n

**call mcp__underpaint__render** `{"path": "hum.up", "out": "hum-now-playing.png", "node": "NowPlaying/page/body/progress"}`

> **result** mcp__underpaint__render: NowPlaying 393x852: 0 errors, 0 warnings, no defects\nWrote the clean image (786x1704 px, no defect boxes) to hum-now-playing.png.\nImage: NowPlaying/page/body/progress at 2.00x, box x=20 y=551 w=353 h=80.\n[Image: source: ~/.claude/projects/-private-tmp-claude-501-s-780461912077-scratchpad-underpaint-agentx-sessions-hum-work/7bb50481-1b39-40ed-8a79-24eefbdc44af/tool-results/mcp-underpaint-blob-1797954686312-57ko3f.png] [+1 image]

![seen 04-render.png](seen/04-render.png)

**call mcp__underpaint__canvas** `{"path": "hum.up"}`

> **result** mcp__underpaint__canvas: Started the editor: http://127.0.0.1:60727/?file=hum.up\nOpen this URL in a browser to see and edit the file live. The server runs in the background and stops by itself after 2 hours without visitors.

**assistant:** The now-playing screen for Hum is ready, designed at iPhone size (393 × 852). The checker finds no layout, contrast or touch-target problems at that size, or at 375 and 402 px wide.

**Design choices**
- **The cover sets the colours.** The sample album is a print of a cat asleep on a rainy windowsill. The background is the night teal in its window, the text is its paper cream, and the one accent is its lamp coral. The cover keeps its printed border, so it looks like a physical sleeve.
- **The scrubber is the Hum idea.** The part you've heard is a vibrating coral string, and the part still to come is a flat, quiet line. In the built app, the string could move while music plays and settle flat when you pause.
- **Coral is used in only three places:** the played part of the song, the pause button and the liked heart. Shuffle and repeat are shown switched off, in a muted grey-teal.
- **Secondary controls stay quiet.** Speaker choice ("Kitchen"), lyrics and up next sit in one muted row at the bottom, within thumb reach.

**Before you build it**
- The song, artist and album names are placeholders I made up, and the cover comes from Underpaint's built-in library.
- The colours are matched to this one cover. If they should change with each album, you'll need a rule for picking them that keeps the text readable.
- I only designed the playing state, not paused, loading or very long song titles.

You can edit the screen live at http://127.0.0.1:60727/?file=hum.up. The editor stops by itself after two hours without visitors.

Files are in the current folder:
- hum.up
- hum-now-playing.png
