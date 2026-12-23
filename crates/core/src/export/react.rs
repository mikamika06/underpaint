use super::assets::{self, Assets};
use super::html::{esc, num};
use super::names::{pascal, slug};
use super::style::{self, Ctx, Decl, Tag};
use super::theme::Theme;
use super::tw;
use super::{File, Input, Options};
use crate::layout::Scene;
use crate::model::Kind;
use super::components;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

pub const VERSIONS: &[(&str, &str)] = &[
    ("react", "^19.3.1"),
    ("react-dom", "^19.3.1"),
    ("tailwind-merge", "^3.7.3"),
    ("@tailwindcss/vite", "^4.3.5"),
    ("@types/react", "^19.3.4"),
    ("@types/react-dom", "^19.3.0"),
    ("@vitejs/plugin-react", "^6.4.0"),
    ("tailwindcss", "^4.3.5"),
    ("typescript", "^5.9.3"),
    ("vite", "^8.4.5"),
];

fn version(name: &str) -> &'static str {
    VERSIONS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v).unwrap_or("latest")
}

pub fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

pub fn jsx_text(s: &str) -> String {
    let plain = !s.is_empty()
        && !s.starts_with(' ')
        && !s.ends_with(' ')
        && !s.contains("  ")
        && !s.chars().any(|c| matches!(c, '{' | '}' | '<' | '>' | '&' | '\n' | '\t' | '\\'));
    if plain {
        s.to_string()
    } else {
        format!("{{{}}}", js_string(s))
    }
}

pub fn jsx_text_inline(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let plain = !s.starts_with(' ')
        && !s.ends_with(' ')
        && !s.contains("  ")
        && !s.chars().any(|c| matches!(c, '{' | '}' | '<' | '>' | '&' | '\n' | '\t' | '\\'));
    if plain {
        s.to_string()
    } else {
        format!("{{{}}}", js_string(s))
    }
}

fn css_style_object(css: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    for decl in css.split(';') {
        let Some((k, v)) = decl.split_once(':') else { continue };
        let k = k.trim();
        if k.is_empty() {
            continue;
        }
        let mut key = String::new();
        let mut up = false;
        for ch in k.chars() {
            if ch == '-' {
                up = true;
            } else if up {
                key.push(ch.to_ascii_uppercase());
                up = false;
            } else {
                key.push(ch);
            }
        }
        parts.push(format!("{}: {}", key, js_string(v.trim())));
    }
    format!("{{{{ {} }}}}", parts.join(", "))
}

fn span_style(sp: &crate::text::Span, deco: Option<(bool, bool)>, theme: &Theme) -> String {
    let mut c = String::new();
    if let Some(f) = &sp.family {
        c.push_str(&format!("font-family:{};", crate::text::css_stack(f)));
    }
    if let Some(v) = sp.size {
        c.push_str(&format!("font-size:{}px;", num(v)));
    }
    if let Some(v) = sp.weight {
        c.push_str(&format!("font-weight:{};", v.round()));
    }
    if let Some(v) = sp.italic {
        c.push_str(if v { "font-style:italic;" } else { "font-style:normal;" });
    }
    if let Some(v) = sp.color {
        match theme.color(v) {
            Some(n) if theme.varies(v) => c.push_str(&format!("color:var(--color-{});", n)),
            _ => c.push_str(&format!("color:{};", v.hex())),
        }
    }
    if let Some(v) = sp.tracking {
        c.push_str(&format!("letter-spacing:{}px;", num(v)));
    }
    if let Some(v) = sp.case {
        c.push_str(&format!("text-transform:{};", v.css()));
    }
    if let Some(f) = &sp.features {
        c.push_str(&format!("font-feature-settings:{};", f.iter().map(|x| x.css()).collect::<Vec<_>>().join(",")));
    }
    if let Some((u, s)) = deco {
        c.push_str(deco_css(u, s));
    }
    c
}

fn deco_css(u: bool, s: bool) -> &'static str {
    match (u, s) {
        (false, false) => "text-decoration:none;",
        (true, false) => "text-decoration:underline;",
        (false, true) => "text-decoration:line-through;",
        (true, true) => "text-decoration:underline line-through;",
    }
}

pub fn span_parts(e: &crate::model::El, theme: &Theme) -> Option<Vec<(String, String)>> {
    if e.spans.is_empty() {
        return Some(Vec::new());
    }
    if (e.valign != crate::text::VAlign::Top && e.max_lines.is_none()) || e.spans.iter().any(|s| s.underline.is_some() || s.strike.is_some()) {
        return None;
    }
    Some(
        e.spans
            .iter()
            .map(|sp| {
                let css = span_style(sp, None, theme);
                (sp.text.clone(), if css.is_empty() { String::new() } else { css_style_object(&css) })
            })
            .collect(),
    )
}

pub fn rich_text(e: &crate::model::El, theme: &Theme) -> String {
    let own = e.text.as_deref().unwrap_or("");
    let wrap = e.valign != crate::text::VAlign::Top && e.max_lines.is_none();
    if e.spans.is_empty() && !wrap {
        return jsx_text(own);
    }
    let split = e.spans.iter().any(|s| s.underline.is_some() || s.strike.is_some());
    let mut out = String::new();
    if !own.is_empty() {
        if split {
            out.push_str(&format!("<span style={}>{}</span>", css_style_object(deco_css(e.underline, e.strike)), jsx_text_inline(own)));
        } else {
            out.push_str(&jsx_text_inline(own));
        }
    }
    for sp in &e.spans {
        let deco = if split { Some((sp.underline.unwrap_or(e.underline), sp.strike.unwrap_or(e.strike))) } else { None };
        let css = span_style(sp, deco, theme);
        if css.is_empty() {
            out.push_str(&jsx_text_inline(&sp.text));
        } else {
            out.push_str(&format!("<span style={}>{}</span>", css_style_object(&css), jsx_text_inline(&sp.text)));
        }
    }
    if wrap {
        out = format!("<div>{}</div>", out);
    }
    out
}

pub struct Icons {
    pub used: BTreeMap<String, (String, String)>,
}

impl Icons {
    pub fn component(&mut self, name: &str) -> Option<String> {
        let icon = crate::icons::resolve(name)?;
        let comp = format!("Icon{}", pascal(&icon.name));
        let attrs = if icon.outline {
            "viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" strokeWidth={2} strokeLinecap=\"round\" strokeLinejoin=\"round\"".to_string()
        } else {
            format!("viewBox=\"0 0 {v} {v}\" fill=\"currentColor\" stroke=\"none\"", v = num(icon.view))
        };
        self.used.insert(comp.clone(), (attrs, icon.svg.clone()));
        Some(comp)
    }

    fn file(&self) -> String {
        let mut out = String::from("import type { SVGProps } from \"react\";\n\ntype IconProps = SVGProps<SVGSVGElement>;\n");
        for (comp, (attrs, svg)) in &self.used {
            let body = svg.replace("/><", " />\n      <").replace("\"/>", "\" />");
            let _ = write!(
                out,
                "\nexport function {}(props: IconProps) {{\n  return (\n    <svg {} aria-hidden=\"true\" {{...props}}>\n      {}\n    </svg>\n  );\n}}\n",
                comp, attrs, body
            );
        }
        out
    }
}

pub struct ScreenOut {
    pub name: String,
    pub file: String,
    pub code: String,
}

struct Writer<'a> {
    s: &'a Scene,
    cx: Ctx,
    decls: Vec<Vec<Decl>>,
    themes: Vec<Theme>,
    eff: Vec<Option<usize>>,
    theme: &'a Theme,
    assets: &'a Assets,
    icons: &'a mut Icons,
    annotate: bool,
    calls: Option<&'a HashMap<(usize, usize), components::Call>>,
    index: usize,
    used_components: Vec<String>,
}

impl<'a> Writer<'a> {
    fn class_names(&self, i: usize) -> String {
        let t = self.eff[i].and_then(|m| self.themes.get(m)).unwrap_or(self.theme);
        tw::classes(&self.decls[i], t).join(" ")
    }

    fn attrs(&self, i: usize) -> String {
        let n = &self.s.nodes[i];
        let e = &n.el;
        let tag = self.cx.tags[i];
        let mut a = String::new();
        match tag {
            Tag::Button => {
                a.push_str(" type=\"button\"");
                if e.role.as_deref() == Some("tab") {
                    a.push_str(" role=\"tab\"");
                }
            }
            Tag::A => a.push_str(" href=\"#\""),
            Tag::Div if e.kind == Kind::Image => {
                let _ = write!(a, " role=\"img\" aria-label={}", js_attr(e.alt.as_deref().unwrap_or("")));
            }
            Tag::Div => {
                if let Some(r) = &e.role {
                    let _ = write!(a, " role={}", js_attr(r));
                }
            }
            _ => {}
        }
        if let Some(l) = &e.label {
            if !matches!(tag, Tag::Img) {
                let _ = write!(a, " aria-label={}", js_attr(l));
            }
        }
        let cls = self.class_names(i);
        if !cls.is_empty() {
            let _ = write!(a, " className=\"{}\"", cls);
        }
        if self.annotate {
            let _ = write!(a, " data-p={} data-k=\"{}\"", js_attr(&n.path), e.kind.as_str());
        }
        a
    }

    fn node(&mut self, i: usize, depth: usize, out: &mut String) {
        if let Some(c) = self.calls.and_then(|m| m.get(&(self.index, i))) {
            if !self.used_components.contains(&c.name) {
                self.used_components.push(c.name.clone());
            }
            let pad = "  ".repeat(depth);
            if c.children.is_empty() {
                let _ = writeln!(out, "{}{} />", pad, c.open);
            } else {
                let _ = writeln!(out, "{}{}>", pad, c.open);
                for &k in &c.children {
                    self.node(k, depth + 1, out);
                }
                let _ = writeln!(out, "{}</{}>", pad, c.name);
            }
            return;
        }
        let n = &self.s.nodes[i];
        let e = &n.el;
        let tag = self.cx.tags[i];
        let pad = "  ".repeat(depth);
        let attrs = self.attrs(i);
        match tag {
            Tag::Img => {
                let src = self.assets.path_for(self.s, i).unwrap_or_default();
                let _ = writeln!(out, "{}<img{} src=\"{}\" alt={} />", pad, attrs, esc(&src), js_attr(e.alt.as_deref().unwrap_or("")));
            }
            Tag::Input => {
                let _ = writeln!(out, "{}<input{} type=\"text\" defaultValue={} />", pad, attrs, js_attr(&style::text_content(self.s, i)));
            }
            Tag::Svg => {
                let comp = self.icons.component(e.icon.as_deref().unwrap_or(""));
                let mut extra = String::new();
                if (e.icon_stroke - 2.0).abs() > 1e-6 {
                    let _ = write!(extra, " strokeWidth={{{}}}", num(e.icon_stroke));
                }
                if e.label.is_some() {
                    extra.push_str(" role=\"img\" aria-hidden={false}");
                }
                match comp {
                    Some(c) => {
                        let _ = writeln!(out, "{}<{}{}{} />", pad, c, attrs, extra);
                    }
                    None => {
                        let _ = writeln!(out, "{}<svg{} viewBox=\"0 0 24 24\" aria-hidden=\"true\" />", pad, attrs);
                    }
                }
            }
            Tag::Shape => {
                let svg = super::shape::build(e, n.rect.w, n.rect.h, &format!("s{}", i), true, self.theme);
                let _ = writeln!(out, "{}<svg{} viewBox=\"0 0 {} {}\" overflow=\"visible\" aria-hidden=\"true\">", pad, attrs, num(n.rect.w), num(n.rect.h));
                out.push_str(&svg.inner(&format!("{}  ", pad)));
                let _ = writeln!(out, "{}</svg>", pad);
            }
            Tag::P | Tag::Span | Tag::H(_) => {
                let _ = writeln!(out, "{}<{}{}>{}</{}>", pad, tag.name(), attrs, rich_text(e, self.theme), tag.name());
            }
            _ => {
                if n.children.is_empty() {
                    let _ = writeln!(out, "{}<{}{} />", pad, tag.name(), attrs);
                } else {
                    let _ = writeln!(out, "{}<{}{}>", pad, tag.name(), attrs);
                    let kids = n.children.clone();
                    for c in kids {
                        self.node(c, depth + 1, out);
                    }
                    let _ = writeln!(out, "{}</{}>", pad, tag.name());
                }
            }
        }
    }
}

pub fn js_attr(s: &str) -> String {
    if s.chars().any(|c| matches!(c, '"' | '\\' | '\n' | '{' | '}')) {
        format!("{{{}}}", js_string(s))
    } else {
        format!("\"{}\"", s)
    }
}

pub fn screen_component_name(s: &Scene) -> String {
    pascal(&s.name)
}

pub fn screen(s: &Scene, doc: &crate::ast::Doc, theme: &Theme, assets: &Assets, icons: &mut Icons, annotate: bool, calls: Option<&HashMap<(usize, usize), components::Call>>, index: usize) -> ScreenOut {
    let cx = style::ctx_doc(s, doc);
    let decls: Vec<Vec<Decl>> = (0..s.nodes.len()).map(|i| style::node(s, i, &cx)).collect();
    let mut eff: Vec<Option<usize>> = vec![None; s.nodes.len()];
    for i in 0..s.nodes.len() {
        eff[i] = cx.modes[i].or_else(|| s.nodes[i].parent.and_then(|p| eff[p]));
    }
    let themes: Vec<Theme> = (0..theme.modes.len()).map(|m| theme.for_mode(m)).collect();
    let name = screen_component_name(s);
    let mut w = Writer { s, cx, decls, themes, eff, theme, assets, icons, annotate, calls, index, used_components: Vec::new() };
    let mut body = String::new();
    w.node(0, 2, &mut body);
    let mut comps = w.used_components.clone();
    comps.sort();
    let used: Vec<String> = w.icons.used.keys().filter(|k| body.contains(&format!("<{} ", k))).cloned().collect();
    let mut code = String::new();
    for c in &comps {
        let _ = writeln!(code, "import {{ {} }} from \"../components/{}\";", c, c);
    }
    if !used.is_empty() {
        let _ = writeln!(code, "import {{ {} }} from \"../icons\";", used.join(", "));
    }
    if !code.is_empty() {
        code.push('\n');
    }
    let _ = write!(code, "export function {}() {{\n  return (\n{}  );\n}}\n", name, body);
    ScreenOut { name: name.clone(), file: format!("src/screens/{}.tsx", name), code }
}

fn package_json(name: &str, merge: bool) -> String {
    let deps: Vec<&str> = if merge { vec!["react", "react-dom", "tailwind-merge"] } else { vec!["react", "react-dom"] };
    let dev = ["@tailwindcss/vite", "@types/react", "@types/react-dom", "@vitejs/plugin-react", "tailwindcss", "typescript", "vite"];
    let list = |names: &[&str]| names.iter().map(|n| format!("    \"{}\": \"{}\"", n, version(n))).collect::<Vec<_>>().join(",\n");
    format!(
        "{{\n  \"name\": \"{}\",\n  \"private\": true,\n  \"version\": \"0.1.0\",\n  \"type\": \"module\",\n  \"scripts\": {{\n    \"dev\": \"vite\",\n    \"build\": \"tsc && vite build\",\n    \"preview\": \"vite preview\"\n  }},\n  \"dependencies\": {{\n{}\n  }},\n  \"devDependencies\": {{\n{}\n  }}\n}}\n",
        name,
        list(&deps),
        list(&dev)
    )
}

const VITE_CONFIG: &str = "import { defineConfig } from \"vite\";
import react from \"@vitejs/plugin-react\";
import tailwindcss from \"@tailwindcss/vite\";

export default defineConfig({
  base: \"./\",
  plugins: [react(), tailwindcss()],
});
";

const TSCONFIG: &str = "{
  \"compilerOptions\": {
    \"target\": \"ES2022\",
    \"lib\": [\"ES2022\", \"DOM\", \"DOM.Iterable\"],
    \"module\": \"ESNext\",
    \"moduleResolution\": \"bundler\",
    \"jsx\": \"react-jsx\",
    \"strict\": true,
    \"noEmit\": true,
    \"skipLibCheck\": true,
    \"isolatedModules\": true,
    \"noUnusedLocals\": true,
    \"types\": [\"vite/client\"]
  },
  \"include\": [\"src\"]
}
";

const MAIN: &str = "import { StrictMode } from \"react\";
import { createRoot } from \"react-dom/client\";
import { App } from \"./App\";
import \"./index.css\";

createRoot(document.getElementById(\"root\")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
";

fn index_html(title: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\">\n  <head>\n    <meta charset=\"UTF-8\" />\n    <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\" />\n    <title>{}</title>\n  </head>\n  <body>\n    <div id=\"root\"></div>\n    <script type=\"module\" src=\"/src/main.tsx\"></script>\n  </body>\n</html>\n",
        esc(title)
    )
}

fn index_css(theme: &Theme, assets: &Assets) -> String {
    format!(
        "@import \"tailwindcss\";\n\n{}{}\n@layer base {{\n  body {{\n    min-height: 100vh;\n    background: #E9E9EC;\n    font-kerning: normal;\n    -webkit-font-smoothing: antialiased;\n    -moz-osx-font-smoothing: grayscale;\n  }}\n\n  img {{\n    max-width: none;\n  }}\n\n  button {{\n    text-align: inherit;\n    cursor: pointer;\n  }}\n\n  input {{\n    min-width: 0;\n    outline: none;\n  }}\n}}\n",
        assets.font_faces(&|f| format!("/fonts/{}", f.file)),
        tw::theme_css(theme)
    )
}

fn app(screens: &[ScreenOut], slugs: &[String]) -> String {
    let mut out = String::new();
    if screens.len() == 1 {
        let _ = write!(out, "import {{ {} }} from \"./screens/{}\";\n\nexport function App() {{\n  return <{} />;\n}}\n", screens[0].name, screens[0].name, screens[0].name);
        return out;
    }
    out.push_str("import { useEffect, useState } from \"react\";\n");
    for s in screens {
        let _ = writeln!(out, "import {{ {} }} from \"./screens/{}\";", s.name, s.name);
    }
    out.push_str("\nconst screens = {\n");
    for (s, k) in screens.iter().zip(slugs) {
        let _ = writeln!(out, "  {}: {},", js_key(k), s.name);
    }
    out.push_str("};\n\ntype ScreenName = keyof typeof screens;\n\n");
    let _ = write!(
        out,
        "function current(): ScreenName {{\n  const key = window.location.hash.slice(1);\n  return key in screens ? (key as ScreenName) : {};\n}}\n\n",
        js_string(&slugs[0])
    );
    out.push_str(
        "export function App() {\n  const [name, setName] = useState(current);\n  useEffect(() => {\n    const onHash = () => setName(current());\n    window.addEventListener(\"hashchange\", onHash);\n    return () => window.removeEventListener(\"hashchange\", onHash);\n  }, []);\n  const Screen = screens[name];\n  return <Screen />;\n}\n",
    );
    out
}

fn js_key(k: &str) -> String {
    if k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        k.to_string()
    } else {
        js_string(k)
    }
}

pub fn screen_slugs(scenes: &[&Scene]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in scenes {
        let mut b = slug(&s.name);
        if b.is_empty() {
            b = "screen".into();
        }
        let mut k = b.clone();
        let mut n = 2;
        while out.contains(&k) {
            k = format!("{}-{}", b, n);
            n += 1;
        }
        out.push(k);
    }
    out
}

pub fn project(input: &Input, mut theme: Theme, opts: &Options) -> Vec<File> {
    let assets = assets::collect(input);
    theme.urls = assets.urls("/");
    let mut icons = Icons { used: BTreeMap::new() };
    let lib = if opts.annotate { None } else { Some(components::library(input, &theme, &assets)) };
    let mut comp_files: Vec<File> = Vec::new();
    if let Some(l) = &lib {
        for m in &l.models {
            let g = components::generate(m, &mut icons);
            comp_files.push(File::text(g.file, g.code));
        }
    }
    let calls = lib.as_ref().map(|l| &l.calls);
    let mut screens: Vec<ScreenOut> = Vec::new();
    for (si, s) in input.scenes.iter().enumerate() {
        let mut so = screen(s, &input.loaded.doc, &theme, &assets, &mut icons, opts.annotate, calls, si);
        let mut n = 2;
        let base = so.name.clone();
        while screens.iter().any(|x| x.name == so.name) {
            so.name = format!("{}{}", base, n);
            so.code = so.code.replacen(&format!("export function {}()", base), &format!("export function {}()", so.name), 1);
            so.file = format!("src/screens/{}.tsx", so.name);
            n += 1;
        }
        screens.push(so);
    }
    let slugs = screen_slugs(&input.scenes);
    let title = input.scenes.first().map(|s| s.name.clone()).unwrap_or_default();
    let pkg = {
        let b = slug(&title);
        if b.is_empty() {
            "underpaint-export".to_string()
        } else {
            b
        }
    };
    let mut out = vec![
        File::text("package.json", package_json(&pkg, !comp_files.is_empty())),
        File::text("vite.config.ts", VITE_CONFIG),
        File::text("tsconfig.json", TSCONFIG),
        File::text("index.html", index_html(&title)),
        File::text(".gitignore", "node_modules\ndist\n"),
        File::text("src/main.tsx", MAIN),
        File::text("src/App.tsx", app(&screens, &slugs)),
        File::text("src/index.css", index_css(&theme, &assets)),
    ];
    if !icons.used.is_empty() {
        out.push(File::text("src/icons.tsx", icons.file()));
    }
    if !comp_files.is_empty() {
        out.push(File::text("src/lib/cn.ts", components::cn_file(&theme)));
    }
    out.extend(comp_files);
    for s in screens {
        out.push(File::text(s.file, s.code));
    }
    out.extend(assets.font_files("public/fonts/"));
    out.extend(assets.image_files("public/"));
    out
}

pub fn snippets(input: &Input, mut theme: Theme) -> Vec<File> {
    let assets = assets::collect(input);
    theme.urls = assets.urls("/");
    let mut icons = Icons { used: BTreeMap::new() };
    let mut out = Vec::new();
    for s in &input.scenes {
        let so = screen(s, &input.loaded.doc, &theme, &assets, &mut icons, false, None, 0);
        out.push(File::text(format!("{}.tsx", so.name), so.code));
    }
    if !icons.used.is_empty() {
        out.push(File::text("icons.tsx", icons.file()));
    }
    out.push(File::text("theme.css", tw::theme_css(&theme)));
    out
}
