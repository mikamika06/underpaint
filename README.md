# Underpaint: Figma for AI agents

Underpaint is an open-source Figma alternative made for coding agents. Your agent designs real app and web screens,
you open and edit them like in Figma, and they export to React that runs. One 21 MB binary; the Figma desktop app
installs 293 MB.

<p align="center">
  <img src="hero/hero.gif" width="830" alt="Claude Code types one sentence, the screen builds itself in the Underpaint editor, one element is dragged in the editor, and the exported React app runs in a browser">
</p>

**Try it in 10 seconds:** [open the editor and the gallery in your browser](https://apps-for-ai-agents.github.io/underpaint/)
· [download for macOS, Windows and Linux](https://github.com/apps-for-ai-agents/underpaint/releases/latest)

**Against an agent writing plain HTML** (same model, six screens, a rebrand, then dark mode; 3 runs each): 7 font sizes vs 12 to 16, 0 contrast failures at every step vs some in every HTML run (up to 10), and a median 170 s and $0.66 vs 246 s and $0.99 ([side by side](#same-app-two-agents)).

## Install

```sh
# macOS (Apple silicon)
curl -L https://github.com/apps-for-ai-agents/underpaint/releases/latest/download/underpaint-macos-arm64.tar.gz | tar xz
xattr -d com.apple.quarantine underpaint-macos-arm64/underpaint

# Linux (x86_64)
curl -L https://github.com/apps-for-ai-agents/underpaint/releases/latest/download/underpaint-linux-x86_64.tar.gz | tar xz

# Windows (x86_64): download underpaint-windows-x86_64.zip from the latest release

# From source (Rust and Node)
git clone https://github.com/apps-for-ai-agents/underpaint && cd underpaint
rustup target add wasm32-unknown-unknown
tools/build-wasm.sh && (cd editor && npm ci && npm run build) && cargo install --path crates/cli

# Put it on your PATH, then give it to Claude Code
mv underpaint-*/underpaint ~/.local/bin/
claude mcp add underpaint -- underpaint mcp
```

Then ask your agent for a screen: *"Design the home screen of a premium banking app. iPhone, dark."*
Open what it made with `underpaint open home.up`, edit it, and run `underpaint export home.up --to react -o app`.

## What one sentence gets you

Every screen below was designed by Claude Code in a headless session that had only the Underpaint tools, the
prompt shown and one line asking it to use those tools. Each took one attempt, then got one edit in the editor
(a drag, a colour or a text change, driven by a script through the editor UI), and was exported to React and HTML.
The full gallery, with transcripts, the edits and the running exports, is [on the project page](https://apps-for-ai-agents.github.io/underpaint/gallery/);
its files are in [`gallery/`](gallery/).

| Screen | Prompt | Time | React vs canvas |
|---|---|---|---|
| ![Kestrel banking app home screen in dark mode: total balance, Send, Request, Exchange and Top up, two cards and recent transactions](gallery/kestrel/home/screen.webp) | "Design the home screen of Kestrel, a premium banking app: balance, cards, quick actions, recent transactions. iPhone, dark." | 81 s | 0.74% px |
| ![Hum music player now-playing screen: an illustrated album cover of a cat asleep on a rainy windowsill, track title, waveform progress bar and playback controls](gallery/hum/now-playing/screen.webp) | "Design the now-playing screen of Hum, a music player." | 54 s | 0.30% px |
| ![Tally analytics dashboard: monthly recurring revenue with a waterfall chart, five key metrics, a retention cohort table, revenue at risk and revenue by plan](gallery/tally/overview/screen.webp) | "Design the overview dashboard of Tally, a subscription revenue analytics SaaS." | 100 s | 0.48% px |
| ![Slate landing page hero: the headline Your team's day, with room left in it, a sign-up button and a team calendar with one free slot highlighted](gallery/slate/hero/screen.webp) | "Design the landing page hero for Slate, a calm calendar app for teams." | 87 s | 0.24% px |

### Same app, two agents

Home, list and profile in light and dark after the third prompt, from run 1 of 3 per arm. The method and every run
are in [DESIGN.md §12](DESIGN.md#agent-bench-against-plain-html-2026-12-23).

![Two rows of phone screens for Fern, a plant shop. Top: the agent writing plain HTML, 13 font sizes, 14 spacing values, 2 contrast failures. Bottom: the agent with Underpaint, 7 font sizes, 10 spacing values, 0 contrast failures.](docs/bench.webp)

## How it works

- **A format agents write easily.** Screens are short indented `.up` text files: frames, auto layout, grid, free
  frames with constraints, components with variants, tokens with light and dark modes, real fonts, 3,700 icons
  (Lucide and Phosphor) and a library of photos. See [`AGENTS.md`](AGENTS.md) and [`docs/FORMAT.md`](docs/FORMAT.md).
- **A checker with numbers and fixes.** Contrast below WCAG, small tap targets, misaligned edges, spacing off the
  scale, text overflow, safe areas, broken layout at phone width, missing icons: each defect comes with its node,
  line, measurement and fix, and the agent gets a screenshot with the defects marked.
- **An editor.** Layers, pages, auto layout, components and variants, styles and modes, undo, live reload while the
  agent writes, in the browser or as a native window on macOS and Windows.
- **Export.** Clean HTML/CSS and React + Tailwind with typed components, checked against the canvas pixel by pixel.
- **MCP server and CLI.** `underpaint mcp` for Claude Code and other agents; render, check, patch, layout, export and the rest are also CLI commands.

## Is Underpaint a Figma alternative?

For an AI agent, yes. Claude Code or any other MCP client designs the screens in Underpaint, and you edit them in an
editor with layers, pages, auto layout, components and variants, and light and dark modes, then export React or
HTML. It is free, MIT-licensed and runs on your machine with no account, on macOS, Linux and Windows; on Linux the
editor opens in your browser. It does not open `.fig` files, though `underpaint import figma FILE.json` turns the
JSON of Figma's REST API into a `.up` document, and it has no shared team workspace.

## Numbers

Every number above is measured; the method for each is in [DESIGN.md §12](DESIGN.md#12-measurements).

---

Underpaint is not affiliated with, endorsed by or connected to Figma, Inc. "Figma" is a trademark of Figma, Inc.,
used here only to describe what kind of tool this is.
