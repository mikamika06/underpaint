import io
import json
import os
import re
import sys

from PIL import Image

ITEMS = [
    ("portrait-01", "Woman in her late twenties with a short black bob and a cream knit sweater", "woman young asian korean bob sweater warm beige calm avatar"),
    ("portrait-02", "Man in his thirties with a short beard and an olive overshirt in front of green leaves", "man black african beard green outdoor avatar"),
    ("portrait-03", "Woman in her sixties with silver hair and a white linen shirt by the sea", "woman older senior grey silver hair sea coast avatar"),
    ("portrait-04", "Young man with curly black hair and a denim jacket in golden light", "man young indian south-asian curly denim golden avatar"),
    ("portrait-05", "Woman in her forties with dark curly hair and a terracotta blouse", "woman latina mexican curly terracotta warm avatar"),
    ("portrait-06", "Man in his seventies with round glasses and a grey cardigan in a library", "man older senior japanese asian glasses books avatar"),
    ("portrait-07", "Young woman with long box braids and a mustard top under a blue sky", "woman young black african braids yellow sky avatar"),
    ("portrait-08", "Man in his forties with salt-and-pepper stubble and a navy sweater", "man middle-eastern lebanese stubble navy grey avatar"),
    ("portrait-09", "Woman in her thirties with red hair and freckles in an autumn park", "woman red hair freckles irish autumn green avatar"),
    ("portrait-10", "Young person with short bleached hair and a black t-shirt on grey", "person young asian vietnamese blond nonbinary grey studio avatar"),
    ("portrait-11", "Bald man in his fifties with a warm smile in a workshop", "man older bald italian workshop maker smile avatar"),
    ("portrait-12", "Woman in her thirties wearing a sage green hijab", "woman south-asian pakistani hijab muslim green avatar"),
    ("album-01", "Swirling iridescent liquid in cobalt, violet and gold", "album cover music electronic ambient blue purple liquid abstract"),
    ("album-02", "A lone figure walking through a wheat field at dusk", "album cover music folk indie field sunset film warm"),
    ("album-03", "Mid-century collage of an ochre circle, a cobalt half-moon and black bars", "album cover music jazz collage geometric modernist"),
    ("album-04", "Hooded figure from behind in red neon haze", "album cover music hip-hop rap red neon dark smoke"),
    ("album-05", "Marble sculpture face in profile against black", "album cover music classical marble statue dark"),
    ("album-06", "Glossy candy-coloured 3D shapes on peach", "album cover music pop pastel 3d playful pink"),
    ("album-07", "Brutalist concrete building in black and white", "album cover music techno electronic architecture monochrome"),
    ("album-08", "Risograph illustration of a cat asleep on a rainy night window sill", "album cover music lofi chill illustration cat night"),
    ("album-09", "Concert crowd with raised hands under orange stage lights", "album cover music rock live concert crowd"),
    ("album-10", "Woman's profile in warm golden light and champagne satin", "album cover music soul r&b rnb golden warm"),
    ("product-01", "Sand beige over-ear headphones on pale grey", "product headphones audio electronics beige shop"),
    ("product-02", "White leather sneaker on light blue-grey", "product shoe sneaker fashion white shop"),
    ("product-03", "Amber glass dropper bottle on a travertine block", "product skincare beauty serum bottle cosmetics shop"),
    ("product-04", "White ceramic pour-over coffee dripper and carafe", "product coffee kitchen ceramic home shop"),
    ("product-05", "Olive waxed canvas backpack with tan leather straps", "product bag backpack travel fashion green shop"),
    ("product-06", "Smartwatch with a sage green strap", "product watch smartwatch wearable electronics green shop"),
    ("place-01", "Bright Scandinavian living room with a linen sofa and an olive tree", "place interior home living room scandinavian bright rental"),
    ("place-02", "Whitewashed coastal village above a turquoise bay at golden hour", "place travel coast sea village greece mediterranean summer"),
    ("place-03", "Cosy coffee shop with a wooden counter and pendant lights", "place interior cafe coffee shop restaurant warm"),
    ("place-04", "Black timber cabin with glowing windows in a misty pine forest", "place travel cabin forest nature stay rental"),
    ("place-05", "Rainy cobblestone street at night with glowing shop windows", "place city street night rain europe travel"),
    ("place-06", "Calm hotel bedroom with white linen and a ceramic lamp", "place interior hotel bedroom stay booking"),
    ("food-01", "Bowl of tonkotsu ramen with a soft egg and chashu", "food ramen japanese noodles soup dinner dark"),
    ("food-02", "Avocado toast with a poached egg on a pale plate", "food breakfast brunch avocado toast egg healthy"),
    ("food-03", "Grain bowl with salmon, edamame, mango and avocado", "food poke bowl salad healthy lunch salmon"),
    ("food-04", "Croissants and a pain au chocolat with an espresso", "food bakery pastry croissant coffee breakfast"),
    ("texture-01", "Warm off-white cotton paper", "texture paper background light warm subtle"),
    ("texture-02", "Frosted glass with soft peach, lilac and blue light", "texture abstract gradient glass pastel background"),
    ("texture-03", "Dark green marble with white and gold veins", "texture marble stone dark green luxury background"),
    ("texture-04", "Sand-coloured linen fabric with soft folds", "texture fabric linen sand neutral background"),
]

KIND = {"portrait": "portrait", "album": "album", "product": "product", "place": "place", "food": "food", "texture": "texture"}


def encode(path, long_side, quality):
    im = Image.open(path).convert("RGB")
    k = long_side / max(im.size)
    if k < 1:
        im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    buf = io.BytesIO()
    im.save(buf, "JPEG", quality=quality, optimize=True, progressive=False, subsampling="4:2:0")
    return im.size, buf.getvalue()


def main():
    if len(sys.argv) < 2:
        raise SystemExit("usage: build_library.py SOURCE_DIR [OUT_DIR]")
    src = sys.argv[1]
    root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
    out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(root, "assets", "library")
    manifest = []
    total = 0
    for name, alt, tags in ITEMS:
        p = os.path.join(src, name + ".png")
        if not os.path.exists(p):
            p = os.path.join(src, name + ".jpg")
        (w, h), data = encode(p, 800, 74)
        open(os.path.join(out, name + ".jpg"), "wb").write(data)
        total += len(data)
        manifest.append({"name": name, "kind": KIND[name.split("-")[0]], "w": w, "h": h, "bytes": len(data), "alt": alt, "tags": tags.split()})
    with open(os.path.join(out, "manifest.json"), "w") as f:
        f.write("[\n" + ",\n".join(json.dumps(m, ensure_ascii=False) for m in manifest) + "\n]\n")
    rs = os.path.join(root, "crates", "core", "src", "library.rs")
    text = open(rs).read()
    lines = "".join('    ("%s", include_bytes!("../../../assets/library/%s.jpg")),\n' % (n, n) for n, _, _ in ITEMS)
    text = re.sub(r'(#\[cfg\(feature = "embed-library"\)\]\nstatic FILES: &\[\(&str, &\[u8\]\)\] = &\[\n)(.*?)(\];)', lambda m: m.group(1) + lines + m.group(3), text, count=1, flags=re.S)
    open(rs, "w").write(text)
    print("%d images, %d bytes total, %d bytes average" % (len(ITEMS), total, total // len(ITEMS)))


if __name__ == "__main__":
    main()
