# Images: the library and generated art

A design without pictures looks unfinished. Underpaint gives agents two sources that need no files and no
network: a library of 42 photos built into the binary, and procedural art drawn at any size.

## The library: `lib:`

```
image cover "lib:album-01" w=344 h=344 radius=12 fit=cover alt="Liquid Hours album cover"
Avatar src="lib:portrait-04"                       // in a component parameter
image hero "lib:place-02" w=393 h=300 fit=cover alt="Whitewashed houses above a turquoise bay"
```

`underpaint images` lists every image with its size, a description and tags; `underpaint images QUERY` searches
them (`images music`, `images portrait woman`, `images dark texture`). The MCP `images` tool returns the same.

| group | names | size | use for |
|---|---|---|---|
| portraits | `lib:portrait-01` .. `12` | 639x800 | avatars, profiles, testimonials, team pages; varied ages and backgrounds |
| album covers | `lib:album-01` .. `10` | 800x800 | players, playlists, podcasts, any square cover art; no text on them |
| products | `lib:product-01` .. `06` | 639x800 | shops: headphones, sneaker, dropper bottle, coffee dripper, backpack, smartwatch |
| places | `lib:place-01` .. `06` | 800x533 | travel and stays, interiors, cafés, cabins, city at night, hotel room |
| food | `lib:food-01` .. `04` | 800x600 | delivery and recipes: ramen, avocado toast, grain bowl, pastries |
| textures | `lib:texture-01` .. `04` | 800x800 | backgrounds: paper, frosted glass light, green marble, linen |

Each image is about 800 px on its long side and about 60 KB, so it stays sharp up to about 400 px wide at 2x.
The images were generated for Underpaint with Google Gemini, show no real people or brands, and are licensed
with the project (`assets/library/LICENSE.txt`). Write `alt` from the description `underpaint images` prints.

Crop with `fit=cover` and a fixed box; portraits are 4:5, places 3:2, food 4:3. For an avatar, put the portrait in a
round frame: `stack w=40 h=40 radius=full clip=true` holding `image "lib:portrait-07" w=fill h=fill fit=cover`.

## Generated art: `art:`

```
image glow "art:aura/7" w=393 h=480 colors="#050506,#22301A,#3C5A12,#0F2B24,#6E8F1E" alt=""
image field "art:grid/13" w=1440 h=760 colors="#08080A,#2F3AA8,#7C3AED" alt=""
image banner "art:noise/8" w=393 h=176 colors="#0E1020,#24307A,#5B3FA8,#B8744E" alt=""
```

`art:KIND/SEED`. The same kind, seed, colours and size give the same pixels on every machine. Another seed gives
another composition in the same style. It is drawn at the node's real size and scale, so it is never blurry.

| kind | what it draws | good for |
|---|---|---|
| `aura` | soft pools of light anchored near the corners, gently warped | balance cards, players, onboarding, hero glows |
| `grain` | an angled gradient with a glow and film grain | cards, posters, covers |
| `blobs` | large soft shapes | playful headers, empty states |
| `waves` | layered paper-cut bands with shading | calm banners (sleep, meditation, weather) |
| `rings` | topographic contour lines | maps, outdoor, data brands |
| `grid` | a fading line grid (odd seeds) or dot grid (even seeds) lit at one spot | developer landing pages, empty canvases |
| `noise` | domain-warped marble | profile covers, album-like art |

### Colours

`colors="#ground,#light1,#light2,..."`: **the first colour is the ground, the others are lights** laid over it.

- A dark ground with one or two saturated lights gives a night glow (players, fintech, landing pages).
- A light ground (the screen background) with warm lights gives a soft morning wash (onboarding, wellness).
- One colour alone: the engine derives a ground and a light from it.
- Without `colors=` each kind uses its own palette.
- Tokens work: `colors="$bg,$accent"`. Hex values with alpha are read without the alpha.

### Text on art

Art is busy at the pixel level, so text on it needs help. Lay a gradient over the art where the text sits and
check contrast:

```
stack card w=fill h=148 radius=24 clip=true
  image art "art:waves/4" w=fill h=148 colors="#1F4A37,#2D6A4F,#5F8F73,#9DBB9F" alt=""
  rect shade w=fill h=148 fill=linear(180,#1230231A 0%,#123023E6 100%)
  col copy w=fill h=148 p=20 justify=end
    text title "Slow breathing for deeper sleep" size=23 lh=28 weight=600 color=#FFFFFF w=240
```

## Your own files

`image "photo.jpg"` still loads a PNG, JPEG or WebP next to the document. A missing file is a `missing-image`
error; a missing `lib:` name is the same error with the closest library names in the message.
