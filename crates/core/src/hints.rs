pub const PROPS: &[&str] = &[
    "w", "h", "minw", "maxw", "minh", "maxh", "aspect", "grow", "gap", "rowgap", "colgap", "pad", "px", "py", "pt",
    "pr", "pb", "pl", "align", "justify", "wrap", "self", "pos", "x", "y", "right", "bottom", "clip", "layout",
    "cols", "rows", "span", "rowspan", "col", "row", "ch", "cv", "rotate", "responsive", "mode", "device", "fill",
    "stroke", "dash", "sides", "radius", "shadow", "inner", "blur", "bgblur", "opacity", "blend", "color", "font",
    "size", "weight", "italic", "lh", "tracking", "valign", "case", "underline", "strike", "maxlines", "tabular",
    "features", "style", "visible", "role", "label", "alt", "href", "overlap", "ignore", "grid", "target", "src",
    "fit", "colors", "sw", "kind", "data", "min", "max", "smooth", "barwidth", "highlight", "thickness", "dots",
    "gridcolor", "points", "d", "vw", "vh", "text", "name",
];

pub const KINDS: &[&str] = &[
    "screen", "frame", "row", "col", "stack", "grid", "free", "rect", "ellipse", "line", "polygon", "star", "path",
    "text", "span", "image", "icon", "chart", "divider", "spacer", "slot",
];

pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev2: Vec<usize> = vec![0; b.len() + 1];
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur: Vec<usize> = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        cur[0] = i;
        for j in 1..=b.len() {
            let cost = if a[i - 1] == b[j - 1] { 0 } else { 1 };
            let mut v = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(prev2[j - 2] + 1);
            }
            cur[j] = v;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()]
}

pub fn nearest<'a, I: IntoIterator<Item = &'a str>>(name: &str, cands: I) -> Vec<&'a str> {
    let low = name.to_ascii_lowercase();
    let limit = (low.chars().count() / 3).clamp(1, 3);
    let mut scored: Vec<(usize, &'a str)> = cands
        .into_iter()
        .filter(|c| *c != name)
        .filter_map(|c| {
            let cl = c.to_ascii_lowercase();
            let d = distance(&low, &cl);
            let prefix = low.len() >= 4 && cl.len() >= 4 && (cl.starts_with(&low) || low.starts_with(&cl));
            if d <= limit || prefix {
                Some((if prefix { d.min(limit) } else { d }, c))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    scored.dedup_by(|a, b| a.1 == b.1);
    scored.into_iter().take(3).map(|(_, c)| c).collect()
}

pub fn did_you_mean<'a, I: IntoIterator<Item = &'a str>>(name: &str, cands: I, prefix: &str) -> String {
    let near = nearest(name, cands);
    match near.len() {
        0 => String::new(),
        1 => format!("; did you mean {}{}?", prefix, near[0]),
        _ => format!("; did you mean {}?", near.iter().map(|c| format!("{}{}", prefix, c)).collect::<Vec<_>>().join(" or ")),
    }
}

pub fn prop_key(k: &str) -> String {
    let mut out = String::with_capacity(k.len() + 2);
    let mut prev_lower = false;
    for c in k.chars() {
        if c.is_ascii_uppercase() {
            if prev_lower {
                out.push('-');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(c);
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

pub fn normalize_key(k: &str) -> String {
    prop_key(k).replace('_', "-")
}

fn clean_num(v: &str) -> String {
    let parts: Vec<String> = v
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|p| !p.is_empty())
        .map(|p| p.trim_end_matches("px").to_string())
        .collect();
    parts.join(",")
}

fn css_flex(v: &str) -> String {
    let t = v.trim().to_ascii_lowercase();
    let t = t.trim_start_matches("flex-").trim_start_matches("space-");
    t.to_string()
}

const STATIC: &str = "the format describes a static screen; draw each state as a component variant (when blocks) or as its own screen";
const MARGIN: &str = "there is no margin: space siblings with gap= on the parent, inset them with pad= (or px, py, pt, pr, pb, pl) on the parent, or put a spacer or a fixed-size rect between them";

pub fn css_hint(key: &str, v: &str) -> Option<String> {
    let k = normalize_key(key);
    let s = match k.as_str() {
        "border-radius" | "corner-radius" | "corners" | "radii" | "rounded-corners" => format!("write radius={} (one number, or tl,tr,br,bl, or full)", clean_num(v)),
        "box-shadow" | "drop-shadow" | "elevation" | "shadows" | "shadow-color" | "text-shadow" => {
            "write shadow=x,y,blur[,spread],colour, for example shadow=0,4,12,#0000001A, or a preset shadow=sm|md|lg|xl".to_string()
        }
        "background-color" | "background-image" | "bgcolor" | "bg-color" | "backdrop" | "background-fill" | "fill-color" => format!("write fill={}", v),
        "margin" | "m" | "mt" | "mr" | "mb" | "ml" | "mx" | "my" | "margin-top" | "margin-right" | "margin-bottom" | "margin-left"
        | "margin-x" | "margin-y" | "margin-horizontal" | "margin-vertical" | "margin-inline" | "margin-block" => MARGIN.to_string(),
        "display" => match v.trim() {
            "none" => "write visible=false (a hidden node takes no space)".to_string(),
            _ => "there is no display: the node kind sets the layout (row, col, stack, grid or free)".to_string(),
        },
        "flex-direction" => match v.trim() {
            "row" | "row-reverse" => "use a row node (or dir=row)".to_string(),
            _ => "use a col node (or dir=col)".to_string(),
        },
        "justify-content" | "justify-items" | "main-axis-alignment" => format!("write justify={}", css_flex(v)),
        "align-items" | "align-content" | "cross-axis-alignment" => format!("write align={}", css_flex(v)),
        "align-self" => format!("write self={}", css_flex(v)),
        "flex-wrap" => "write wrap=true".to_string(),
        "flex-grow" | "flex-1" | "expand" | "expanded" => "write grow=1, or w=fill / h=fill along the parent's direction".to_string(),
        "flex-shrink" | "flex-basis" => "sizes are w and h: a number, fill or hug".to_string(),
        "column-gap" | "col-gap" | "gap-x" => format!("write gap={} (colgap= in a grid)", clean_num(v)),
        "gap-y" => format!("write rowgap={}", clean_num(v)),
        "fontsize" | "text-size" | "font-size-px" | "textsize" => format!("write size={}", clean_num(v)),
        "font-family" | "family" | "typeface" | "fontface" => format!("write font=\"{}\"", v.trim_matches('"')),
        "font-style" => "write italic=true".to_string(),
        "text-transform" => "write case=upper, case=lower or case=title".to_string(),
        "text-decoration" | "text-decoration-line" => "write underline=true or strike=true".to_string(),
        "line-clamp" | "number-of-lines" | "white-space" | "text-overflow" | "ellipsis" | "truncate" => {
            "write maxlines=N on a text with w=fill or a fixed w, so it wraps and ends with an ellipsis".to_string()
        }
        "text-color" | "foreground" | "foreground-color" | "font-color" | "tint" | "tint-color" | "icon-color" | "fill-text" => format!("write color={}", v),
        "border-width" | "border-color" | "border-style" | "outline" | "outline-color" | "stroke-color" | "border-line" => {
            "write stroke=width,colour, for example stroke=1,#E4E4E7".to_string()
        }
        "border-bottom" | "border-top" | "border-left" | "border-right" | "border-x" | "border-y" => {
            let side = k.trim_start_matches("border-");
            format!("write stroke=1,colour sides={}", side)
        }
        "min-width" => format!("write minw={}", clean_num(v)),
        "max-width" => format!("write maxw={}", clean_num(v)),
        "min-height" => format!("write minh={}", clean_num(v)),
        "max-height" => format!("write maxh={}", clean_num(v)),
        "padding-top" => format!("write pt={}", clean_num(v)),
        "padding-right" => format!("write pr={}", clean_num(v)),
        "padding-bottom" => format!("write pb={}", clean_num(v)),
        "padding-left" => format!("write pl={}", clean_num(v)),
        "padding-x" | "padding-horizontal" | "padding-inline" => format!("write px={}", clean_num(v)),
        "padding-y" | "padding-vertical" | "padding-block" => format!("write py={}", clean_num(v)),
        "z-index" | "z" | "elevation-z" | "order" => "later siblings draw on top: in a stack, move the node after the ones it should cover".to_string(),
        "object-fit" | "content-mode" | "resize-mode" => format!("write fit={}", v),
        "transform" | "rotation-deg" | "rotate-deg" => "write rotate=degrees".to_string(),
        "aspect-ratio" => format!("write aspect={}", v.replace('/', ":").replace(' ', "")),
        "cursor" | "transition" | "animation" | "hover" | "on-click" | "onclick" | "on-press" | "onpress" | "on-tap" | "action"
        | "pointer-events" | "disabled" | "active-state" | "pressed" => STATIC.to_string(),
        "class" | "class-name" | "classname" | "variant-class" => "write style=name and define the bundle in a styles block".to_string(),
        "id" | "key" | "ref" => "a node's name goes right after its kind: row header ...".to_string(),
        "inset" | "translate" | "offset" | "left-offset" | "top-offset" => "use pos=abs with x, y, right and bottom".to_string(),
        "lineheight" | "line-spacing" => format!("write lh={}", clean_num(v)),
        "bold" | "font-bold" => "write weight=700 (or weight=bold)".to_string(),
        "icon-size" | "glyph-size" => format!("write size={}", clean_num(v)),
        "value" | "placeholder" | "content" | "title" | "caption" | "string" => format!("put the text in quotes after the kind and name: text \"{}\"", v),
        "alpha" | "transparency" => format!("write opacity={}", v),
        "width-px" | "wd" => format!("write w={}", clean_num(v)),
        "height-px" | "ht" => format!("write h={}", clean_num(v)),
        "stroke-dasharray" | "border-dash" | "dashed" => "write dash=4,4".to_string(),
        "mix-blend" | "blend-mode" => format!("write blend={}", v),
        "backdrop-filter" | "background-blur" | "backdrop-blur-px" => "write bgblur=24 (with a translucent fill)".to_string(),
        "filter" => "write blur=8 to blur the node itself".to_string(),
        _ => return None,
    };
    Some(s)
}

pub fn canonical(alias: &str) -> Option<&'static str> {
    Some(match alias {
        "width" => "w",
        "height" => "h",
        "min-w" => "minw",
        "max-w" => "maxw",
        "min-h" => "minh",
        "max-h" => "maxh",
        "direction" => "dir",
        "spacing" => "gap",
        "row-gap" => "rowgap",
        "padding" => "pad",
        "padx" => "px",
        "pady" => "py",
        "items" | "text-align" => "align",
        "position" => "pos",
        "left" => "x",
        "top" => "y",
        "flex" => "grow",
        "ratio" => "aspect",
        "overflow" => "clip",
        "bg" | "background" => "fill",
        "border" => "stroke",
        "stroke-width" => "sw",
        "rounded" | "corner" => "radius",
        "font-size" => "size",
        "font-weight" => "weight",
        "line-height" | "leading" => "lh",
        "fg" => "color",
        "lines" | "clamp" => "maxlines",
        "letter-spacing" | "ls" => "tracking",
        "aria-label" => "label",
        "family" | "font-family" => "font",
        "backdrop-blur" => "bgblur",
        "mix-blend-mode" => "blend",
        "rotation" => "rotate",
        "hidden" => "visible",
        _ => return None,
    })
}

pub fn unknown_prop(key: &str, v: &str) -> String {
    if let Some(h) = css_hint(key, v) {
        return format!("unknown property `{}`: {}", key, h);
    }
    let norm = normalize_key(key);
    if norm != key.to_ascii_lowercase() {
        if let Some(c) = canonical(&norm) {
            return format!("unknown property `{}`: write {}={}", key, c, v);
        }
        if PROPS.contains(&norm.as_str()) {
            return format!("unknown property `{}`: write {}={}", key, norm, v);
        }
    }
    let low = normalize_key(key);
    format!("unknown property `{}`{}", key, did_you_mean(&low, PROPS.iter().copied(), ""))
}

pub fn kind_hint(kind: &str) -> String {
    let k = kind.to_ascii_lowercase();
    let s = match k.as_str() {
        "button" | "btn" => "draw a button as a row with role=button holding a text (or define component Button)",
        "input" | "textfield" | "textinput" | "field" | "textarea" | "search" | "searchbar" => {
            "draw a field as a row with role=input, a stroke and a placeholder text inside"
        }
        "checkbox" | "switch" | "toggle" | "radio" | "slider" => "draw it from frames and shapes with role= (or define a component)",
        "a" | "link" | "anchor" => "write a text with role=link",
        "ul" | "ol" | "list" | "listview" | "flatlist" | "scrollview" | "scroll" | "nav" | "header" | "footer" | "main" | "aside" | "article" => {
            "use col (or row) and give it a name: col list ..."
        }
        "li" | "item" | "listitem" | "cell" => "use a row (or col) per item",
        "svg" | "vector" | "glyph" => "use icon \"name\" for icons or path d=\"...\" for shapes",
        "circle" | "oval" | "dot" | "avatar-circle" => "use ellipse (or rect radius=full)",
        "img" | "picture" | "photo" | "figure" => "use image \"src\"",
        "h4" | "h5" | "h6" | "paragraph" | "heading" | "title" | "caption" | "body" | "small" | "strong" | "em" | "b" | "i" => {
            "use text \"...\" with size= and weight= (or style=name)"
        }
        "hr" | "separator" | "rule" => "use divider",
        "container" | "wrapper" | "panel" | "card" | "box" | "div" | "view" | "group" | "section" => "use frame, row, col or stack",
        "hstack" | "rows" | "horizontal" | "flexrow" => "use row",
        "colum" | "columns" | "collumn" | "coll" | "vertical" | "flexcol" | "flexcolumn" => "use col",
        "vstack" => "use col",
        "zstack" | "overlay" | "layers" => "use stack",
        "absolute" | "canvas" => "use free (children placed by x and y)",
        _ => "",
    };
    if !s.is_empty() {
        return format!("; {}", s);
    }
    did_you_mean(&k, KINDS.iter().copied(), "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distances_and_suggestions() {
        assert_eq!(distance("radius", "raduis"), 1);
        assert_eq!(distance("color", "colour"), 1);
        assert_eq!(nearest("raduis", PROPS.iter().copied()), vec!["radius"]);
        assert!(unknown_prop("border-radius", "12px").contains("radius=12"));
        assert!(unknown_prop("borderRadius", "8").contains("radius=8"));
        assert!(unknown_prop("box-shadow", "0 4px 12px #000").contains("shadow="));
        assert!(unknown_prop("margin", "8").contains("gap"));
        assert!(unknown_prop("mr", "-8").contains("no margin"));
        assert!(unknown_prop("display", "none").contains("visible=false"));
        assert!(unknown_prop("justifyContent", "space-between").contains("justify=between"));
        assert!(unknown_prop("colour", "#fff").contains("did you mean color"));
        assert!(kind_hint("button").contains("role=button"));
        assert!(kind_hint("colum").contains("col"));
    }
}
