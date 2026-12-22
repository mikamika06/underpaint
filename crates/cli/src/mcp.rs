use underpaint_core::image::b64_encode;
use underpaint_core::layout::Rect;
use underpaint_core::tiny_skia;
use underpaint_core::{checks, diff, icons, layout_json, patch, pick_scene, text::TextSpec, Engine, Loaded, Scene};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

fn tools() -> Value {
    let src_props = json!({
        "file": {"type": "string", "description": "Path to a .up file (relative paths resolve against the server's working directory)."},
        "source": {"type": "string", "description": "Screen source text, used instead of file."},
        "screen": {"type": "string", "description": "Screen name when the file has several."}
    });
    let with = |extra: Value| {
        let mut p = src_props.clone();
        if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
            for (k, v) in e {
                o.insert(k.clone(), v.clone());
            }
        }
        p
    };
    json!([
        {
            "name": "guide",
            "description": "Returns the underpaint screen format reference (node kinds, properties, components, tokens, icons, images, checks). Read it once before writing a screen. topic: taste (rules and the bland-screen checklist), icons, images.",
            "inputSchema": {"type": "object", "properties": {"topic": {"type": "string", "description": "Optional: taste, icons or images."}}}
        },
        {
            "name": "render",
            "description": "Renders a screen to PNG and returns the image. With overlay=true (default) every defect is drawn as a red box with its id and size, and the defects are listed.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "scale": {"type": "number", "description": "Pixel density, default 1."},
                "overlay": {"type": "boolean", "description": "Draw defects on top, default true."},
                "out": {"type": "string", "description": "Also write the PNG (or .svg) to this path."}
            }))}
        },
        {
            "name": "check",
            "description": "Lays out a screen and returns every defect as JSON: text overflow and clipping in px, truncated text, overlaps, WCAG contrast against the real background, touch targets, off-grid values, inconsistent spacing, elements outside the screen, missing alt text. Each defect has a node path, source line, rect, message and fix.",
            "inputSchema": {"type": "object", "properties": with(json!({
                "only": {"type": "array", "items": {"type": "string"}, "description": "Run only these checks."}
            }))}
        },
        {
            "name": "defect",
            "description": "Explains one defect from check (by id such as D2) and returns a zoomed image of the area with the defect drawn.",
            "inputSchema": {"type": "object", "properties": with(json!({"id": {"type": "string"}})), "required": ["id"]}
        },
        {
            "name": "patch",
            "description": "Edits a .up file in place and re-checks it. ops is a list of {op:set,path,props}, {op:unset,path,props:[keys]}, {op:text,path,text}, {op:remove,path}, {op:insert,parent,index,source}, {op:token,name,value} or {op:replace,find,with}. Paths are the node paths from check. Returns what changed, which defects were fixed and which are new.",
            "inputSchema": {"type": "object", "properties": {
                "file": {"type": "string"},
                "ops": {"type": "array", "items": {"type": "object"}},
                "dry_run": {"type": "boolean"}
            }, "required": ["file", "ops"]}
        },
        {
            "name": "diff",
            "description": "Compares two screens (files or sources): moved, resized, added and removed nodes, text and style changes, defects fixed and introduced, changed pixels. Returns a before | after | diff image.",
            "inputSchema": {"type": "object", "properties": {
                "a": {"type": "string", "description": "First .up file."},
                "b": {"type": "string", "description": "Second .up file."},
                "a_source": {"type": "string"},
                "b_source": {"type": "string"},
                "screen": {"type": "string"}
            }}
        },
        {
            "name": "layout",
            "description": "Returns the computed box (x, y, w, h) of every node, by path.",
            "inputSchema": {"type": "object", "properties": src_props}
        },
        {
            "name": "icons",
            "description": "Searches 2,204 Lucide and 1,512 Phosphor icons (6 weights) by meaning; returns `name (tags)` lines, best first. Without a query, explains the sets.",
            "inputSchema": {"type": "object", "properties": {"query": {"type": "string", "description": "What the icon means, for example `bank` or `face id`."}}}
        },
        {
            "name": "images",
            "description": "Lists or searches the built-in image library (lib:portrait-01, lib:album-01, products, places, food, textures) with sizes, descriptions and tags, and explains generated art (art:aura/7 colors=...).",
            "inputSchema": {"type": "object", "properties": {"query": {"type": "string", "description": "For example `music`, `portrait woman`, `dark texture`."}}}
        },
        {
            "name": "kit",
            "description": "Lists the built-in kit: themes, components with their parameters and variants, tokens and styles.",
            "inputSchema": {"type": "object", "properties": {}}
        },
        {
            "name": "measure",
            "description": "Measures a string in the bundled Inter font: width, lines and height.",
            "inputSchema": {"type": "object", "properties": {
                "text": {"type": "string"}, "size": {"type": "number"}, "weight": {"type": "number"}, "width": {"type": "number"}
            }, "required": ["text"]}
        }
    ])
}

fn text_content(t: String) -> Value {
    json!({"type": "text", "text": t})
}

fn image_content(png: &[u8]) -> Value {
    json!({"type": "image", "data": b64_encode(png), "mimeType": "image/png"})
}

fn load_args(eng: &Engine, args: &Value) -> Result<Loaded, String> {
    if let Some(src) = args.get("source").and_then(|v| v.as_str()) {
        let base = std::env::current_dir().ok();
        return eng.parse(src, base.as_deref()).map_err(|e| format!("parse error at line {}: {}", e.line, e.msg));
    }
    match args.get("file").and_then(|v| v.as_str()) {
        Some(f) => crate::load(eng, f),
        None => Err("give either file or source".into()),
    }
}

fn one_scene<'a>(scenes: &'a [Scene], args: &Value) -> Result<&'a Scene, String> {
    pick_scene(scenes, args.get("screen").and_then(|v| v.as_str()))
}

fn summary(r: &checks::Report) -> String {
    let mut s = format!("{}: {} errors, {} warnings", r.screen, r.errors(), r.warnings());
    for d in &r.defects {
        s.push_str(&format!("\n{} [{}] {} | {} | fix: {}", d.id, d.check, d.message, d.path, d.fix));
    }
    s
}

fn crop(pm: &tiny_skia::Pixmap, r: Rect, scale: f32) -> Option<Vec<u8>> {
    let pad = 48.0;
    let x0 = ((r.x - pad) * scale).max(0.0) as u32;
    let y0 = ((r.y - pad) * scale).max(0.0) as u32;
    let x1 = (((r.right() + pad) * scale) as u32).min(pm.width());
    let y1 = (((r.bottom() + pad) * scale) as u32).min(pm.height());
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let rect = tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, x1 - x0, y1 - y0)?;
    Some(underpaint_core::image::encode_png(&pm.clone_rect(rect)?))
}

fn call(eng: &Engine, name: &str, args: &Value) -> Result<Vec<Value>, String> {
    match name {
        "guide" => Ok(vec![text_content(crate::guide(args.get("topic").and_then(|v| v.as_str()).unwrap_or(""))?)]),
        "render" => {
            let loaded = load_args(eng, args)?;
            let scenes = eng.scenes(&loaded);
            let s = one_scene(&scenes, args)?;
            let scale = args.get("scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let overlay = args.get("overlay").and_then(|v| v.as_bool()).unwrap_or(true);
            let r = eng.check(s);
            let png = eng.render_png(s, scale, if overlay { Some(&r) } else { None });
            let mut text = summary(&r);
            if let Some(out) = args.get("out").and_then(|v| v.as_str()) {
                if out.ends_with(".svg") {
                    std::fs::write(out, underpaint_core::svg::export(s, &eng.text, if overlay { Some(&r) } else { None })).map_err(|e| e.to_string())?;
                } else {
                    std::fs::write(out, &png).map_err(|e| e.to_string())?;
                }
                text.push_str(&format!("\nwritten to {}", out));
            }
            Ok(vec![image_content(&png), text_content(text)])
        }
        "check" => {
            let loaded = load_args(eng, args)?;
            let scenes = eng.scenes(&loaded);
            let s = one_scene(&scenes, args)?;
            let only: Option<Vec<String>> = args.get("only").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect());
            let r = checks::run(s, &eng.text, only.as_deref());
            Ok(vec![text_content(serde_json::to_string_pretty(&r.to_json()).unwrap())])
        }
        "defect" => {
            let loaded = load_args(eng, args)?;
            let scenes = eng.scenes(&loaded);
            let s = one_scene(&scenes, args)?;
            let id = args.get("id").and_then(|v| v.as_str()).ok_or("id is required")?;
            let r = eng.check(s);
            let d = r.defects.iter().find(|d| d.id.eq_ignore_ascii_case(id)).ok_or_else(|| format!("no defect {}; there are {}", id, r.defects.len()))?;
            let one = checks::Report { defects: vec![d.clone()], ..r.clone() };
            let scale = 2.0;
            let pm = eng.render(s, scale, Some(&one));
            let mut out = vec![text_content(serde_json::to_string_pretty(&one.to_json()["defects"][0]).unwrap())];
            if let Some(png) = crop(&pm, d.rect, scale) {
                out.insert(0, image_content(&png));
            }
            Ok(out)
        }
        "patch" => {
            let file = args.get("file").and_then(|v| v.as_str()).ok_or("file is required")?;
            let ops = args.get("ops").and_then(|v| v.as_array()).ok_or("ops must be an array")?;
            let src = std::fs::read_to_string(file).map_err(|e| format!("{}: {}", file, e))?;
            let before = crate::load(eng, file)?;
            let sa = eng.scenes(&before);
            let (out, log) = patch::apply(&src, ops)?;
            let base = Path::new(file).parent().map(|p| if p.as_os_str().is_empty() { PathBuf::from(".") } else { p.to_path_buf() });
            let after = eng.parse(&out, base.as_deref()).map_err(|e| e.to_string())?;
            let sb = eng.scenes(&after);
            let mut text = log.join("\n");
            if let (Some(a), Some(b)) = (sa.first(), sb.first()) {
                let ra = eng.check(a);
                let rb = eng.check(b);
                let d = diff::diff_scenes(a, b, &ra, &rb);
                text.push_str(&format!("\n\n{}", summary(&rb)));
                if !d.fixed.is_empty() {
                    text.push_str(&format!("\n\nfixed:\n{}", d.fixed.join("\n")));
                }
                if !d.introduced.is_empty() {
                    text.push_str(&format!("\n\nnew:\n{}", d.introduced.join("\n")));
                }
            }
            if args.get("dry_run").and_then(|v| v.as_bool()).unwrap_or(false) {
                text.push_str(&format!("\n\n(dry run, file not written)\n{}", out));
            } else {
                std::fs::write(file, &out).map_err(|e| e.to_string())?;
            }
            Ok(vec![text_content(text)])
        }
        "diff" => {
            let la = match (args.get("a_source").and_then(|v| v.as_str()), args.get("a").and_then(|v| v.as_str())) {
                (Some(s), _) => eng.parse(s, std::env::current_dir().ok().as_deref()).map_err(|e| e.to_string())?,
                (None, Some(f)) => crate::load(eng, f)?,
                _ => return Err("give a or a_source".into()),
            };
            let lb = match (args.get("b_source").and_then(|v| v.as_str()), args.get("b").and_then(|v| v.as_str())) {
                (Some(s), _) => eng.parse(s, std::env::current_dir().ok().as_deref()).map_err(|e| e.to_string())?,
                (None, Some(f)) => crate::load(eng, f)?,
                _ => return Err("give b or b_source".into()),
            };
            let sa = eng.scenes(&la);
            let sb = eng.scenes(&lb);
            let a = one_scene(&sa, args)?;
            let b = one_scene(&sb, args)?;
            let ra = eng.check(a);
            let rb = eng.check(b);
            let mut d = diff::diff_scenes(a, b, &ra, &rb);
            let pa = eng.render(a, 1.0, None);
            let pb = eng.render(b, 1.0, None);
            let img = diff::pixel_diff(&pa, &pb, &mut d, 1.0);
            Ok(vec![image_content(&underpaint_core::image::encode_png(&img)), text_content(serde_json::to_string_pretty(&d.to_json()).unwrap())])
        }
        "layout" => {
            let loaded = load_args(eng, args)?;
            let scenes = eng.scenes(&loaded);
            let s = one_scene(&scenes, args)?;
            Ok(vec![text_content(serde_json::to_string_pretty(&layout_json(s)).unwrap())])
        }
        "icons" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            Ok(vec![text_content(icons::listing(q, 16))])
        }
        "images" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            Ok(vec![text_content(underpaint_core::library::listing(q))])
        }
        "kit" => Ok(vec![text_content(underpaint_core::kit::listing())]),
        "measure" => {
            let t = args.get("text").and_then(|v| v.as_str()).ok_or("text is required")?;
            let size = args.get("size").and_then(|v| v.as_f64()).unwrap_or(16.0) as f32;
            let weight = args.get("weight").and_then(|v| v.as_f64()).unwrap_or(400.0) as f32;
            let width = args.get("width").and_then(|v| v.as_f64()).map(|w| w as f32);
            let lh = underpaint_core::model::default_line_height(size);
            let tl = eng.text.layout(&TextSpec { text: t.into(), size, weight, tracking: 0.0, line_height: lh, upper: false }, width, None);
            Ok(vec![text_content(json!({"width": tl.width, "lines": tl.lines.len(), "height": tl.lines.len() as f32 * lh}).to_string())])
        }
        other => Err(format!("unknown tool {}", other)),
    }
}

fn respond(out: &mut impl Write, id: &Value, result: Value) {
    let msg = json!({"jsonrpc": "2.0", "id": id, "result": result});
    let _ = writeln!(out, "{}", msg);
    let _ = out.flush();
}

fn respond_err(out: &mut impl Write, id: &Value, code: i64, message: &str) {
    let msg = json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}});
    let _ = writeln!(out, "{}", msg);
    let _ = out.flush();
}

pub fn handle(eng: &Engine, msg: &Value, out: &mut impl Write) {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let Some(id) = id else { return };
    match method {
        "initialize" => {
            let pv = msg.pointer("/params/protocolVersion").and_then(|v| v.as_str()).unwrap_or("2025-06-18");
            respond(
                out,
                &id,
                json!({
                    "protocolVersion": pv,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "underpaint", "version": underpaint_core::VERSION},
                    "instructions": "Write screens in the .up format (call guide once), then call check or render. Fix defects with patch and check again until there are no errors."
                }),
            );
        }
        "ping" => respond(out, &id, json!({})),
        "tools/list" => respond(out, &id, json!({"tools": tools()})),
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("");
            let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
            match call(eng, name, &args) {
                Ok(content) => respond(out, &id, json!({"content": content, "isError": false})),
                Err(e) => respond(out, &id, json!({"content": [text_content(e)], "isError": true})),
            }
        }
        "resources/list" => respond(out, &id, json!({"resources": []})),
        "prompts/list" => respond(out, &id, json!({"prompts": []})),
        _ => respond_err(out, &id, -32601, &format!("method not found: {}", method)),
    }
}

pub fn serve() {
    let eng = Engine::new();
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        match serde_json::from_str::<Value>(t) {
            Ok(Value::Array(batch)) => {
                for m in batch {
                    handle(&eng, &m, &mut stdout);
                }
            }
            Ok(m) => handle(&eng, &m, &mut stdout),
            Err(e) => respond_err(&mut stdout, &Value::Null, -32700, &format!("parse error: {}", e)),
        }
    }
}
