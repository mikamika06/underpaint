use crate::doc;
use crate::seen;
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use underpaint_core::image::{b64_encode, encode_png};
use underpaint_core::tiny_skia;
use underpaint_core::{diff, icons, layout_json, Engine, Loaded, Rect, Report, Scene};

pub const MODERN: &str = "2026-07-28";
pub const LEGACY: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

pub const INSTRUCTIONS: &str = "Underpaint is a design canvas for agents: you write app and web screens in the .up text format, it draws them and lists every layout and accessibility defect with a concrete fix, and a human opens the same file in a Figma-like editor.
1. Call guide once before your first screen.
2. write(path, text) saves a .up file and returns, in the same call, its parse errors, the defects of every screen and the rendered image. Keep all screens of one product in one file.
3. Fix defects with patch (small edits by node path) or write (whole file), and judge each image as a designer would, not only by the defect list.
4. render shows a screen, a node close up or the whole page; canvas(path) gives the human a live editor URL; export turns a screen into code.
Red defect boxes appear only on the images returned to you; files written with out= are always clean.
A person may edit the same file between your calls: when a tool says it was changed outside, keep those changes (patch, or read before write); write refuses to overwrite them unless force is true.";

pub struct Ctx {
    pub eng: Engine,
    log: Option<std::fs::File>,
    start: Instant,
    wrote: std::cell::RefCell<Option<String>>,
}

fn tool(name: &str, title: &str, desc: &str, props: Value, required: &[&str], read_only: bool) -> Value {
    let mut schema = json!({"type": "object", "properties": props});
    if !required.is_empty() {
        schema["required"] = json!(required);
    }
    let mut t = json!({"name": name, "title": title, "description": desc, "inputSchema": schema});
    t["annotations"] = json!({"readOnlyHint": read_only, "destructiveHint": false, "openWorldHint": false});
    t
}

pub fn tools() -> Value {
    let path = json!({"type": "string", "description": "Path of the .up file, relative to the working directory or absolute."});
    let screen = json!({"type": "string", "description": "Screen name; several as A,B. Default: every screen of the file."});
    let modes = json!({"type": ["string", "array"], "items": {"type": "string"}, "description": "Token modes to draw: \"all\" or a list such as [\"light\",\"dark\"]. Every chosen screen once per mode, defects grouped by mode. A screen with its own mode= keeps it."});
    let width = json!({"type": "number", "description": "Lay the screen out again at this width (px) before drawing or checking, to test a responsive screen."});
    let topics = crate::guide_topics();
    let guide_desc = if topics.is_empty() {
        "The .up format and how to design good screens with it. Call it once before writing your first screen.".to_string()
    } else {
        format!("The .up format and how to design good screens with it. Call it once, without a topic, before writing your first screen. Topics for more detail: {}.", topics.join(", "))
    };
    json!([
        tool(
            "guide",
            "Underpaint guide",
            &guide_desc,
            json!({"topic": {"type": "string", "description": "Optional topic name."}}),
            &[],
            true
        ),
        tool(
            "write",
            "Write a document",
            "Creates or replaces a .up file and checks it in the same call. A file that parses is stored in the canonical layout (as `underpaint fmt` prints it), so later edits by people or tools diff cleanly. Returns every parse error with its line, the defect list of each screen (id, check, node path, line, message, fix) and the rendered image: the screen, or the whole page side by side when the file has several screens. Defects are boxed in red on that image only.",
            json!({
                "path": path,
                "text": {"type": "string", "description": "The complete .up document."},
                "render": {"type": "boolean", "description": "Return the image too (default true)."},
                "force": {"type": "boolean", "description": "Write even though the file was changed in the editor or by hand since you last saw it. This erases the person's edits; use it only when the user asks for that."}
            }),
            &["path", "text"],
            false
        ),
        tool(
            "read",
            "Read a document",
            "Returns a .up file with line numbers (the numbers that errors and defects refer to) and the list of its screens.",
            json!({"path": path}),
            &["path"],
            true
        ),
        tool(
            "patch",
            "Edit a document",
            "Edits a .up file in place, then re-checks it: returns what changed, which defects were fixed, which are new, and the image of the edited screens. ops run in order, all or none: {\"op\":\"set\",\"path\":P,\"props\":{\"w\":120,\"fill\":\"#111\",\"shadow\":null}} (null removes a prop); {\"op\":\"text\",\"path\":P,\"value\":\"New\"}; {\"op\":\"insert\",\"parent\":P,\"index\":0,\"source\":\".up lines\"} (no index appends); {\"op\":\"delete\",\"path\":P}; {\"op\":\"move\",\"path\":P,\"parent\":P2,\"index\":0}; {\"op\":\"rename\",\"path\":P,\"name\":\"title\"}; {\"op\":\"token\",\"name\":\"accent\",\"value\":\"#5B5BD6\"} (sets the first mode and derives the others from the kit, or give \"values\":{\"dark\":\"#8B8BF0\"}); {\"op\":\"theme\",\"accent\":\"#C2410C\",\"font\":\"Manrope\",\"radius\":12} (a rebrand in one call: the whole accent family in every mode with contrast checked, the font of every text style, every radius token; each key optional); {\"op\":\"replace\",\"find\":\"exact text\",\"with\":\"new text\"} (must match once, column spacing may differ; works even while the file does not parse). A prop the node or component does not have fails the edit and the error lists the valid settings. A path is Screen/name/name as in the defect list; an unnamed node is its kind, numbered when siblings share it: Home/list/row[2]. Inside a component instance, set inner layers by path too (Home/pay/label).",
            json!({
                "path": path,
                "ops": {"type": "array", "items": {"type": "object"}, "description": "Edits, applied in order; all or none."},
                "render": {"type": "boolean", "description": "Return the image of the edited screens (default true)."}
            }),
            &["path", "ops"],
            false
        ),
        tool(
            "render",
            "Render",
            "Draws a screen and returns the image with its defect list. Without screen, a file with several screens is drawn as one board, all screens side by side with their titles, like a Figma page. Images are scaled to fit 1568 px; to see detail, give one screen, or node to zoom into one layer. out also writes clean images without defect boxes, for the user: a .png or .svg file name writes one file (the board, or the one screen), and a folder writes every drawn screen as its own PNG, <screen>.png, in one call. With text instead of path it draws that source without saving anything, to try an idea. To show light and dark, call it once with modes \"all\" and out a folder: one board comes back (a row per mode) and the folder gets <screen>.png for the first mode and <screen>-<mode>.png for the others, such as home.png and home-dark.png.",
            json!({
                "path": path,
                "text": {"type": "string", "description": "Draw this .up source instead of a file; nothing is saved."},
                "screen": screen,
                "page": {"type": "string", "description": "Draw this page of the file as a board (default: the first page)."},
                "node": {"type": "string", "description": "Zoom into this node (a path from the defect list)."},
                "overlay": {"type": "boolean", "description": "Box defects in red on the returned image (default true)."},
                "scale": {"type": "number", "description": "Pixel density wanted (default 2); lowered to fit the image limit."},
                "width": width,
                "modes": modes,
                "out": {"type": "string", "description": "Also write clean images: a .png or .svg file, or a folder (no image extension) that gets one PNG per screen, <screen>.png, and with modes also <screen>-<mode>.png."}
            }),
            &[],
            false
        ),
        tool(
            "check",
            "Check",
            "Lays out each screen and lists every defect without an image: text overflow and clipping in px, truncated text, overlaps, WCAG contrast against the real pixels behind the text, touch targets, off-grid values, uneven spacing, nodes outside the screen, missing alt text, unknown props, icons and tokens. Each defect has an id, node path, source line, message and fix. With text instead of path it checks that source without saving it.",
            json!({
                "path": path,
                "text": {"type": "string", "description": "Check this .up source instead of a file; nothing is saved."},
                "screen": screen,
                "only": {"type": "array", "items": {"type": "string"}, "description": "Run only these checks."},
                "width": width,
                "modes": modes
            }),
            &[],
            true
        ),
        tool(
            "defect",
            "Show a defect",
            "Returns a zoomed image of one defect (by id from the defect list, such as D2) with its details.",
            json!({"path": path, "id": {"type": "string"}, "screen": {"type": "string", "description": "Screen of the defect when several screens have the same id."}}),
            &["path", "id"],
            true
        ),
        tool(
            "export",
            "Export code",
            "Turns screens into code files on disk (one folder per screen under out, default ./export) and lists them. Targets: html (HTML and CSS with the fonts beside it).",
            json!({
                "path": path,
                "screen": screen,
                "target": {"type": "string", "enum": ["html", "react", "swiftui"], "description": "Default html."},
                "out": {"type": "string", "description": "Folder to write into (default export)."}
            }),
            &["path"],
            false
        ),
        tool(
            "canvas",
            "Open in the editor",
            "Starts the local Underpaint editor for the folder of this file (once per folder, it keeps running in the background) and returns its URL for the human. Changes you write appear in the open editor live, and edits made there are saved to the same file. It does not open a browser itself: give the URL to the user.",
            json!({"path": path}),
            &["path"],
            false
        ),
        tool(
            "icons",
            "Find icons",
            "Searches 2,204 Lucide and 1,512 Phosphor icons (six weights: ph:name, ph:name-fill, -bold, -duotone, -light, -thin) by meaning. Give what the icon means (\"bank\", \"face id\", \"ph:wallet\"); returns `name (tags)` lines, best first. An empty query explains the sets.",
            json!({"query": {"type": "string"}}),
            &[],
            true
        ),
        tool(
            "images",
            "Find images",
            "Lists or searches the built-in image library for image \"lib:name\" (12 portraits, 10 album covers, products, places, food, textures) with sizes, descriptions and tags, and explains generated art (image \"art:aura/7\" colors=...).",
            json!({"query": {"type": "string", "description": "For example music, portrait woman, dark texture."}}),
            &[],
            true
        ),
        tool(
            "kit",
            "Built-in kit",
            "Lists the built-in kit for use \"underpaint:kit\" or use \"underpaint:kit/THEME\": themes, components with their parameters and variants, tokens and styles.",
            json!({}),
            &[],
            true
        ),
        tool(
            "layout",
            "Layout boxes",
            "Returns the computed box (x, y, w, h) of every node of a screen by path, for exact alignment work.",
            json!({"path": path, "screen": {"type": "string"}, "width": width}),
            &["path"],
            true
        ),
        tool(
            "import_figma",
            "Import from Figma",
            "Converts a Figma file JSON (the REST API GET /v1/files/:key response saved to disk) into a .up document, writes it to out, and returns the board image and notes about anything that could not be mapped.",
            json!({
                "path": {"type": "string", "description": "Path of the Figma JSON file."},
                "out": {"type": "string", "description": "Path of the .up file to write (default: same name with .up)."},
                "force": {"type": "boolean", "description": "Overwrite an out file that was changed in the editor or by hand since you last saw it. This erases the person's edits."}
            }),
            &["path"],
            false
        )
    ])
}

fn text_content(t: impl Into<String>) -> Value {
    json!({"type": "text", "text": t.into()})
}

fn image_content(png: &[u8]) -> Value {
    json!({"type": "image", "data": b64_encode(png), "mimeType": "image/png"})
}

struct Out {
    content: Vec<Value>,
    error: bool,
}

impl Out {
    fn text(t: impl Into<String>) -> Out {
        Out { content: vec![text_content(t)], error: false }
    }
    fn fail(t: impl Into<String>) -> Out {
        Out { content: vec![text_content(t)], error: true }
    }
}

fn arg_str<'a>(args: &'a Value, k: &str) -> Option<&'a str> {
    args.get(k).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
}

fn arg_path(args: &Value) -> Result<String, String> {
    arg_str(args, "path").or_else(|| arg_str(args, "file")).map(|s| s.to_string()).ok_or_else(|| "path is required".to_string())
}

fn arg_bool(args: &Value, k: &str, d: bool) -> bool {
    match args.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s == "true" || s == "1",
        _ => d,
    }
}

fn arg_num(args: &Value, k: &str) -> Option<f32> {
    match args.get(k) {
        Some(Value::Number(n)) => n.as_f64().map(|v| v as f32),
        Some(Value::String(s)) => s.parse().ok(),
        _ => None,
    }
}

fn parse_failure(file: &str, src: &str, errs: &[doc::SrcError]) -> String {
    let mut s = format!("{} does not parse ({} error{}), so nothing was drawn:\n", file, errs.len(), if errs.len() == 1 { "" } else { "s" });
    for e in errs {
        s.push_str(&e.show(file, Some(src)));
        s.push('\n');
    }
    s.push_str("Fix these lines with write, or patch with {\"op\":\"replace\"}.");
    s
}

fn load_arg(eng: &Engine, args: &Value) -> Result<(String, Loaded), Out> {
    if let Some(text) = args.get("text").and_then(|v| v.as_str()) {
        let base = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        return doc::parse_all(eng, text, &base).map(|l| (text.to_string(), l)).map_err(|errs| Out::fail(parse_failure("text", text, &errs)));
    }
    let file = arg_path(args).map_err(|_| Out::fail("give path (a .up file) or text (.up source to try without saving)"))?;
    load(eng, &file)
}

fn load(eng: &Engine, file: &str) -> Result<(String, Loaded), Out> {
    doc::load(eng, file).map_err(|(src, errs)| if src.is_empty() { Out::fail(errs.first().map(|e| e.msg.clone()).unwrap_or_default()) } else { Out::fail(parse_failure(file, &src, &errs)) })
}

fn report_block(r: &Report) -> String {
    let mut s = doc::report_line(r);
    if r.defects.is_empty() {
        s.push_str(", no defects");
    }
    s.push('\n');
    for d in &r.defects {
        s.push_str(&format!("  {} {} {} at {}", d.id, d.severity.as_str(), d.check, d.path));
        if d.line > 0 {
            s.push_str(&format!(" (line {})", d.line));
        }
        s.push_str(&format!(": {}", d.message));
        if !d.fix.is_empty() {
            s.push_str(&format!(" Fix: {}", d.fix));
        }
        s.push('\n');
    }
    s
}

fn image_note(w: u32, h: u32, scale: f32, what: &str) -> String {
    if scale < 0.999 {
        format!("Image: {} at {:.2}x ({}x{} px), scaled down to fit; render one screen or a node for detail.", what, scale, w, h)
    } else {
        format!("Image: {} at {:.2}x ({}x{} px).", what, scale, w, h)
    }
}

fn picture(eng: &Engine, list: &[&Scene], reports: &[Report], overlay: bool, want: f32) -> (Vec<u8>, String) {
    if list.len() == 1 {
        let s = list[0];
        let scale = doc::model_scale(s.w, s.h, want);
        let pm = eng.render(s, scale, if overlay { reports.first() } else { None });
        let note = image_note(pm.width(), pm.height(), scale, &format!("screen {}", s.name));
        (encode_png(&pm), note)
    } else {
        let (bw, bh) = doc::board_size(&[list.to_vec()]);
        let scale = doc::model_scale(bw, bh, want);
        let pm = doc::board(eng, list, if overlay { Some(reports) } else { None }, scale);
        let note = image_note(pm.width(), pm.height(), scale, &format!("board of {} screens", list.len()));
        (encode_png(&pm), note)
    }
}

fn crop(pm: &tiny_skia::Pixmap, r: Rect, scale: f32, pad: f32) -> Option<Vec<u8>> {
    let x0 = ((r.x - pad) * scale).max(0.0) as u32;
    let y0 = ((r.y - pad) * scale).max(0.0) as u32;
    let x1 = (((r.right() + pad) * scale) as u32).min(pm.width());
    let y1 = (((r.bottom() + pad) * scale) as u32).min(pm.height());
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    let rect = tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, x1 - x0, y1 - y0)?;
    Some(encode_png(&pm.clone_rect(rect)?))
}

fn screens_named_in(ops: &[Value], scenes: &[Scene]) -> Vec<usize> {
    let mut out = Vec::new();
    for op in ops {
        for k in ["path", "parent"] {
            if let Some(p) = op.get(k).and_then(|v| v.as_str()) {
                let first = p.trim_matches('/').split('/').next().unwrap_or("");
                if let Some(i) = scenes.iter().position(|s| s.name == first) {
                    if !out.contains(&i) {
                        out.push(i);
                    }
                }
            }
        }
    }
    out
}

fn numbered(src: &str) -> String {
    let mut s = String::new();
    for (i, l) in src.lines().enumerate() {
        s.push_str(&format!("{:>4}  {}\n", i + 1, l));
    }
    s
}

fn tool_write(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let Some(text) = args.get("text").and_then(|v| v.as_str()) else { return Out::fail("text is required: the whole .up document") };
    let p = Path::new(&file);
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        if let Err(e) = std::fs::create_dir_all(dir) {
            return Out::fail(format!("{}: {}", dir.display(), e));
        }
    }
    let body = doc::canonical(&if text.ends_with('\n') { text.to_string() } else { format!("{}\n", text) });
    if let Err(e) = doc::write_atomic(p, body.as_bytes()) {
        return Out::fail(format!("{}: {}", file, e));
    }
    ctx.wrote.replace(Some(body.clone()));
    let lines = body.lines().count();
    let eng = &ctx.eng;
    let loaded = match doc::parse_all(eng, &body, &doc::base_of(&file)) {
        Ok(l) => l,
        Err(errs) => return Out::fail(format!("Wrote {} ({} lines). {}", file, lines, parse_failure(&file, &body, &errs))),
    };
    let scenes = doc::scenes(eng, &loaded, None);
    if scenes.is_empty() {
        return Out::text(format!("Wrote {} ({} lines). It has no screen yet; add one: screen Home w=393 h=852", file, lines));
    }
    let reports: Vec<Report> = scenes.iter().map(|s| eng.check_loaded(&loaded, s, None)).collect();
    let list: Vec<&Scene> = scenes.iter().collect();
    let mut t = format!("Wrote {} ({} lines, {} screen{}).\n", file, lines, scenes.len(), if scenes.len() == 1 { "" } else { "s" });
    for r in &reports {
        t.push_str(&report_block(r));
    }
    let mut out = Out::text("");
    if arg_bool(args, "render", true) {
        let (png, note) = picture(eng, &list, &reports, true, 2.0);
        t.push_str(&note);
        out.content = vec![text_content(t), image_content(&png)];
    } else {
        out.content = vec![text_content(t)];
    }
    out
}

fn tool_read(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let src = match std::fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) => return Out::fail(format!("{}: {}", file, e)),
    };
    let mut head = format!("{} ({} lines)", file, src.lines().count());
    match doc::parse_all(&ctx.eng, &src, &doc::base_of(&file)) {
        Ok(l) => {
            let scenes = doc::scenes(&ctx.eng, &l, None);
            let names: Vec<String> = scenes.iter().map(|s| format!("{} {}x{}", s.name, s.w.round(), s.h.round())).collect();
            if !names.is_empty() {
                head.push_str(&format!(", screens: {}", names.join(", ")));
            }
        }
        Err(errs) => head.push_str(&format!(", {} parse error{} (first at line {})", errs.len(), if errs.len() == 1 { "" } else { "s" }, errs[0].line)),
    }
    Out::text(format!("{}\n{}", head, numbered(&src)))
}

fn tool_patch(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let ops: Vec<Value> = match args.get("ops") {
        Some(Value::Array(a)) => a.clone(),
        Some(o @ Value::Object(_)) => vec![o.clone()],
        Some(Value::String(s)) => match serde_json::from_str::<Value>(s) {
            Ok(Value::Array(a)) => a,
            Ok(o @ Value::Object(_)) => vec![o],
            _ => return Out::fail("ops must be a list of edit objects"),
        },
        _ => return Out::fail("ops is required: a list of edits such as {\"op\":\"set\",\"path\":\"Home/title\",\"props\":{\"size\":28}}"),
    };
    let src = match std::fs::read_to_string(&file) {
        Ok(s) => s,
        Err(e) => return Out::fail(format!("{}: {}", file, e)),
    };
    let eng = &ctx.eng;
    let base = doc::base_of(&file);
    let before_loaded = doc::parse_all(eng, &src, &base).ok();
    let before: Option<Vec<Scene>> = before_loaded.as_ref().map(|l| doc::scenes(eng, l, None));
    let (out_text, log) = match doc::apply_ops_checked(eng, &src, &ops, &base, &file) {
        Ok(r) => r,
        Err(e) => return Out::fail(format!("Nothing was changed. {}", e)),
    };
    if let Err(e) = doc::write_atomic(Path::new(&file), out_text.as_bytes()) {
        return Out::fail(format!("{}: {}", file, e));
    }
    ctx.wrote.replace(Some(out_text.clone()));
    let mut t = format!("Patched {}:\n", file);
    for l in &log {
        t.push_str(&format!("  {}\n", l));
    }
    let loaded = match doc::parse_all(eng, &out_text, &base) {
        Ok(l) => l,
        Err(errs) => {
            t.push_str(&parse_failure(&file, &out_text, &errs));
            return Out::fail(t);
        }
    };
    let after = doc::scenes(eng, &loaded, None);
    let reports: Vec<Report> = after.iter().map(|s| eng.check_loaded(&loaded, s, None)).collect();
    let mut touched = screens_named_in(&ops, &after);
    if touched.is_empty() {
        touched = (0..after.len()).collect();
    }
    for &i in &touched {
        let s = &after[i];
        let rb = &reports[i];
        t.push_str(&report_block(rb));
        if let Some(prev) = before.as_ref().and_then(|b| b.iter().find(|p| p.name == s.name)) {
            let ra = match before_loaded.as_ref() {
                Some(bl) => eng.check_loaded(bl, prev, None),
                None => eng.check(prev),
            };
            let d = diff::diff_scenes(prev, s, &ra, rb);
            if !d.fixed.is_empty() {
                t.push_str(&format!("  fixed: {}\n", d.fixed.join("; ")));
            }
            if !d.introduced.is_empty() {
                t.push_str(&format!("  new: {}\n", d.introduced.join("; ")));
            }
        }
    }
    let others: Vec<String> = (0..after.len()).filter(|i| !touched.contains(i)).map(|i| doc::report_line(&reports[i])).collect();
    if !others.is_empty() {
        t.push_str(&format!("Other screens: {}\n", others.join("; ")));
    }
    if arg_bool(args, "render", true) && !touched.is_empty() {
        let list: Vec<&Scene> = touched.iter().map(|&i| &after[i]).collect();
        let reps: Vec<Report> = touched.iter().map(|&i| reports[i].clone()).collect();
        let (png, note) = picture(eng, &list, &reps, true, 2.0);
        t.push_str(&note);
        return Out { content: vec![text_content(t), image_content(&png)], error: false };
    }
    Out::text(t)
}

fn write_clean(eng: &Engine, list: &[&Scene], out: &str, scale: f32) -> Result<String, String> {
    let p = Path::new(out);
    if doc::is_folder_out(out) {
        std::fs::create_dir_all(p).map_err(|e| format!("{}: {}", out, e))?;
        let mut names = Vec::new();
        for s in list {
            let name = format!("{}.png", s.name);
            let path = p.join(&name);
            std::fs::write(&path, encode_png(&eng.render(s, scale, None))).map_err(|e| format!("{}: {}", path.display(), e))?;
            names.push(name);
        }
        return Ok(format!("Wrote {} clean PNG{} (no defect boxes) to {}: {}.", names.len(), if names.len() == 1 { "" } else { "s" }, out, names.join(", ")));
    }
    if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    }
    if out.ends_with(".svg") {
        if list.len() != 1 {
            return Err("SVG is written for one screen; give screen, or use a .png path for the board".into());
        }
        std::fs::write(p, underpaint_core::svg::export(list[0], &eng.text, None)).map_err(|e| format!("{}: {}", out, e))?;
        return Ok(format!("Wrote the clean SVG of {} to {}.", list[0].name, out));
    }
    let pm = if list.len() == 1 { eng.render(list[0], scale, None) } else { doc::board(eng, list, None, scale) };
    std::fs::write(p, encode_png(&pm)).map_err(|e| format!("{}: {}", out, e))?;
    Ok(format!("Wrote the clean image ({}x{} px, no defect boxes) to {}.", pm.width(), pm.height(), out))
}

fn arg_modes(args: &Value, loaded: &Loaded) -> Result<Option<Vec<Option<String>>>, String> {
    let want: Vec<String> = match args.get("modes") {
        Some(Value::String(s)) => match serde_json::from_str::<Vec<String>>(s) {
            Ok(list) => list,
            Err(_) => s.split(',').map(|m| m.trim().to_string()).collect(),
        },
        Some(Value::Array(a)) => a.iter().filter_map(|m| m.as_str().map(str::to_string)).collect(),
        _ => return Ok(None),
    };
    let want: Vec<String> = want.into_iter().filter(|m| !m.is_empty()).collect();
    if want.is_empty() {
        return Ok(None);
    }
    doc::pick_modes(loaded, &want).map(Some)
}

fn mode_report(shots: &[doc::ModeShot]) -> String {
    let mut s = String::new();
    for m in shots {
        s.push_str(&format!("mode {}:\n", m.label()));
        for r in &m.reports {
            s.push_str(&report_block(r));
        }
    }
    s
}

fn tool_render(ctx: &Ctx, args: &Value) -> Out {
    let eng = &ctx.eng;
    let (_, loaded) = match load_arg(eng, args) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let modes = match arg_modes(args, &loaded) {
        Ok(m) => m,
        Err(e) => return Out::fail(e),
    };
    let scenes = doc::scenes(eng, &loaded, arg_num(args, "width"));
    let (list, page_note) = match doc::pick_view(&loaded, &scenes, arg_str(args, "page"), arg_str(args, "screen")) {
        Ok(l) => l,
        Err(e) => return Out::fail(e),
    };
    let overlay = arg_bool(args, "overlay", true);
    let want = arg_num(args, "scale").unwrap_or(2.0).clamp(0.1, 8.0);
    if let Some(modes) = modes {
        if arg_str(args, "node").is_some() {
            return Out::fail("node zooms one picture; drop modes, or drop node");
        }
        let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
        let shots = doc::mode_shots(eng, &loaded, &modes, &names, arg_num(args, "width"), None);
        let mut t = if page_note.is_empty() { String::new() } else { format!("{}\n", page_note) };
        t.push_str(&mode_report(&shots));
        if let Some(out) = arg_str(args, "out") {
            match doc::write_modes(eng, &shots, out, want) {
                Ok(m) => {
                    t.push_str(&m);
                    t.push('\n');
                }
                Err(e) => return Out::fail(e),
            }
        }
        let shapes: Vec<Vec<&Scene>> = shots.iter().map(|m| m.scenes.iter().collect()).collect();
        let (bw, bh) = doc::board_size(&shapes);
        let scale = doc::model_scale(bw, bh, want);
        let pm = doc::board_rows(eng, &doc::cards(&shots, overlay), scale);
        let what = format!("board of {} screen{}, one row per mode ({})", names.len(), if names.len() == 1 { "" } else { "s" }, shots.iter().map(|m| m.label()).collect::<Vec<_>>().join(", "));
        t.push_str(&image_note(pm.width(), pm.height(), scale, &what));
        return Out { content: vec![text_content(t), image_content(&encode_png(&pm))], error: false };
    }
    let reports: Vec<Report> = list.iter().map(|s| eng.check_loaded(&loaded, s, None)).collect();
    let mut t = String::new();
    if !page_note.is_empty() {
        t.push_str(&page_note);
        t.push('\n');
    }
    for r in &reports {
        t.push_str(&report_block(r));
    }
    if let Some(out) = arg_str(args, "out") {
        match write_clean(eng, &list, out, want) {
            Ok(m) => {
                t.push_str(&m);
                t.push('\n');
            }
            Err(e) => return Out::fail(e),
        }
    }
    if let Some(node) = arg_str(args, "node") {
        let found = list.iter().enumerate().find_map(|(i, s)| s.find(node).map(|k| (i, k)));
        let Some((i, k)) = found else {
            return Out::fail(format!("no node {} in {}; node paths look like {}", node, list.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", "), list[0].nodes.get(1).map(|n| n.path.as_str()).unwrap_or("Home/title")));
        };
        let s = list[i];
        let r = s.nodes[k].rect;
        let pad = 24.0;
        let cw = r.w + pad * 2.0;
        let ch = r.h + pad * 2.0;
        let scale = doc::model_scale(cw, ch, want.max(2.0)).min(6.0);
        let pm = eng.render(s, scale, if overlay { Some(&reports[i]) } else { None });
        let real = eng.fit_scale(s, scale);
        return match crop(&pm, r, real, pad) {
            Some(png) => {
                t.push_str(&format!("Image: {} at {:.2}x, box x={} y={} w={} h={}.", node, real, r.x.round(), r.y.round(), r.w.round(), r.h.round()));
                Out { content: vec![text_content(t), image_content(&png)], error: false }
            }
            None => Out::fail(format!("{} has an empty box ({}x{} at {},{})", node, r.w, r.h, r.x, r.y)),
        };
    }
    let (png, note) = picture(eng, &list, &reports, overlay, want);
    t.push_str(&note);
    Out { content: vec![text_content(t), image_content(&png)], error: false }
}

fn tool_check(ctx: &Ctx, args: &Value) -> Out {
    let eng = &ctx.eng;
    let (_, loaded) = match load_arg(eng, args) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let scenes = doc::scenes(eng, &loaded, arg_num(args, "width"));
    let list = match doc::pick_screens(&scenes, arg_str(args, "screen")) {
        Ok(l) => l,
        Err(e) => return Out::fail(e),
    };
    let only: Option<Vec<String>> = args.get("only").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect());
    match arg_modes(args, &loaded) {
        Ok(Some(modes)) => {
            let names: Vec<String> = list.iter().map(|s| s.name.clone()).collect();
            return Out::text(mode_report(&doc::mode_shots(eng, &loaded, &modes, &names, arg_num(args, "width"), only.as_deref())));
        }
        Ok(None) => {}
        Err(e) => return Out::fail(e),
    }
    let mut t = String::new();
    for s in list {
        let r = eng.check_loaded(&loaded, s, only.as_deref());
        t.push_str(&report_block(&r));
    }
    Out::text(t)
}

fn tool_defect(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let Some(id) = arg_str(args, "id") else { return Out::fail("id is required, such as D2") };
    let eng = &ctx.eng;
    let (_, loaded) = match load(eng, &file) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let scenes = doc::scenes(eng, &loaded, None);
    let list = match doc::pick_screens(&scenes, arg_str(args, "screen")) {
        Ok(l) => l,
        Err(e) => return Out::fail(e),
    };
    let mut hits = Vec::new();
    for s in &list {
        let r = eng.check_loaded(&loaded, s, None);
        if let Some(d) = r.defects.iter().find(|d| d.id.eq_ignore_ascii_case(id)) {
            hits.push((*s, r.clone(), d.clone()));
        }
    }
    if hits.len() > 1 {
        return Out::fail(format!("{} exists on several screens ({}); give screen", id, hits.iter().map(|h| h.0.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let Some((s, r, d)) = hits.pop() else {
        return Out::fail(format!("no defect {}; the screens have {}", id, list.iter().map(|s| format!("{}: {}", s.name, eng.check_loaded(&loaded, s, None).defects.len())).collect::<Vec<_>>().join(", ")));
    };
    let one = Report { defects: vec![d.clone()], ..r };
    let scale = 2.0;
    let pm = eng.render(s, scale, Some(&one));
    let real = eng.fit_scale(s, scale);
    let mut content = vec![text_content(format!("{}\n{}", s.name, report_block(&one).lines().skip(1).collect::<Vec<_>>().join("\n")))];
    if let Some(png) = crop(&pm, d.rect, real, 48.0) {
        content.push(image_content(&png));
    }
    Out { content, error: false }
}

fn tool_export(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let eng = &ctx.eng;
    let (_, loaded) = match load(eng, &file) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let scenes = doc::scenes(eng, &loaded, None);
    let list = match doc::pick_screens(&scenes, arg_str(args, "screen")) {
        Ok(l) => l,
        Err(e) => return Out::fail(e),
    };
    let target = arg_str(args, "target").unwrap_or("html").to_ascii_lowercase();
    let dir = PathBuf::from(arg_str(args, "out").unwrap_or("export"));
    match crate::export::export(eng, &loaded, &list, &target, &dir) {
        Ok(files) => Out::text(format!("Exported {} screen{} as {}:\n{}", list.len(), if list.len() == 1 { "" } else { "s" }, target, files.iter().map(|f| format!("  {}", f.display())).collect::<Vec<_>>().join("\n"))),
        Err(e) => Out::fail(e),
    }
}

fn tool_canvas(_ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    match crate::server::ensure_background(Path::new(&file)) {
        Ok((url, fresh)) => Out::text(format!(
            "{} {}\nOpen this URL in a browser to see and edit the file live. The server {} and stops by itself after 2 hours without visitors.",
            if fresh { "Started the editor:" } else { "The editor is already running:" },
            url,
            if fresh { "runs in the background" } else { "keeps running" }
        )),
        Err(e) => Out::fail(e),
    }
}

fn tool_icons(args: &Value) -> Out {
    Out::text(icons::listing(arg_str(args, "query").unwrap_or(""), 16))
}

fn tool_layout(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let eng = &ctx.eng;
    let (_, loaded) = match load(eng, &file) {
        Ok(v) => v,
        Err(o) => return o,
    };
    let scenes = doc::scenes(eng, &loaded, arg_num(args, "width"));
    let list = match doc::pick_screens(&scenes, arg_str(args, "screen")) {
        Ok(l) => l,
        Err(e) => return Out::fail(e),
    };
    let v: Vec<Value> = list.iter().map(|s| layout_json(s)).collect();
    Out::text(serde_json::to_string(&if v.len() == 1 { v[0].clone() } else { json!(v) }).unwrap_or_default())
}

fn tool_import_figma(ctx: &Ctx, args: &Value) -> Out {
    let file = match arg_path(args) {
        Ok(f) => f,
        Err(e) => return Out::fail(e),
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => return Out::fail(format!("{}: {}", file, e)),
    };
    let res = match underpaint_core::import::figma::to_up(&text) {
        Ok(r) => r,
        Err(e) => return Out::fail(format!("{}: {}", file, e)),
    };
    let out = arg_str(args, "out").map(|s| s.to_string()).unwrap_or_else(|| Path::new(&file).with_extension("up").to_string_lossy().to_string());
    let outside = std::fs::read_to_string(&out).ok().filter(|c| *c != res.text).and_then(|c| seen::changes(&out, &c));
    if let Some(list) = outside.filter(|_| !arg_bool(args, "force", false)) {
        return Out::fail(format!("{} was not written: it was changed outside since you last saw it (in the editor or by hand):\n{}Import to another path with out, or read the file first. force: true overwrites it and erases these edits.", out, list));
    }
    if let Err(e) = doc::write_atomic(Path::new(&out), res.text.as_bytes()) {
        return Out::fail(format!("{}: {}", out, e));
    }
    let mut t = format!("Imported {} into {}: {} pages, {} frames, {} components, {} layers.\n", file, out, res.pages, res.frames, res.components, res.nodes);
    if !res.images.is_empty() {
        t.push_str(&format!("  note: {} image fills point at images/<ref>.png next to {}\n", res.images.len(), out));
    }
    for w in res.warnings.iter().take(30) {
        t.push_str(&format!("  note: {}\n", w));
    }
    let eng = &ctx.eng;
    match doc::parse_all(eng, &res.text, &doc::base_of(&out)) {
        Ok(l) => {
            let scenes = doc::scenes(eng, &l, None);
            if scenes.is_empty() {
                return Out::text(t);
            }
            let list: Vec<&Scene> = scenes.iter().collect();
            let reports: Vec<Report> = list.iter().map(|s| eng.check_loaded(&l, s, None)).collect();
            let (png, note) = picture(eng, &list, &reports, false, 2.0);
            t.push_str(&note);
            Out { content: vec![text_content(t), image_content(&png)], error: false }
        }
        Err(errs) => {
            t.push_str(&parse_failure(&out, &res.text, &errs));
            Out::fail(t)
        }
    }
}

const SEEING: &[&str] = &["write", "read", "patch", "render", "check", "defect", "layout", "export"];

fn call(ctx: &Ctx, name: &str, args: &Value) -> Option<Out> {
    let drawn_from_text = matches!(name, "render" | "check") && args.get("text").map(|v| v.is_string()).unwrap_or(false);
    let Some(file) = arg_path(args).ok().filter(|_| SEEING.contains(&name) && !drawn_from_text) else {
        return dispatch(ctx, name, args);
    };
    let current = std::fs::read_to_string(&file).ok();
    let outside = current.as_deref().and_then(|c| seen::changes(&file, c));
    if name == "write" && !arg_bool(args, "force", false) {
        let same = match (args.get("text").and_then(|v| v.as_str()), current.as_deref()) {
            (Some(new), Some(old)) => doc::canonical(&format!("{}\n", new.trim_end_matches('\n'))) == doc::canonical(old),
            _ => false,
        };
        if let Some(list) = outside.as_ref().filter(|_| !same) {
            return Some(Out::fail(format!("{} was not written: it was changed outside since you last saw it (in the editor or by hand):\n{}Read the file and make your change on top of it, or use patch. force: true writes your text anyway and erases these edits.", file, list)));
        }
    }
    ctx.wrote.replace(None);
    let mut out = dispatch(ctx, name, args)?;
    match ctx.wrote.take() {
        Some(text) => seen::remember(&file, &text),
        None => {
            if let Some(text) = current.filter(|_| !out.error && (name == "read" || !seen::has(&file))) {
                seen::remember(&file, &text);
            }
        }
    }
    if let Some(list) = outside.filter(|_| name != "write") {
        if let Some(t) = out.content.iter_mut().find(|c| c["type"] == "text") {
            let body = t["text"].as_str().unwrap_or("").to_string();
            t["text"] = json!(format!("Changed outside since you last saw this file (in the editor or by hand):\n{}Keep these changes.\n\n{}", list, body));
        }
    }
    Some(out)
}

fn dispatch(ctx: &Ctx, name: &str, args: &Value) -> Option<Out> {
    Some(match name {
        "guide" => match crate::guide_text(arg_str(args, "topic")) {
            Ok(t) => Out::text(t),
            Err(e) => Out::fail(e),
        },
        "write" => tool_write(ctx, args),
        "read" => tool_read(ctx, args),
        "patch" => tool_patch(ctx, args),
        "render" => tool_render(ctx, args),
        "check" => tool_check(ctx, args),
        "defect" => tool_defect(ctx, args),
        "export" => tool_export(ctx, args),
        "canvas" => tool_canvas(ctx, args),
        "icons" => tool_icons(args),
        "images" => Out::text(underpaint_core::library::listing(arg_str(args, "query").unwrap_or(""))),
        "kit" => Out::text(underpaint_core::kit::listing()),
        "layout" => tool_layout(ctx, args),
        "import_figma" => tool_import_figma(ctx, args),
        _ => return None,
    })
}

fn rpc_result(id: &Value, mut result: Value, modern: bool) -> Value {
    if modern {
        result["resultType"] = json!("complete");
        let meta = result.get("_meta").cloned().unwrap_or(json!({}));
        let mut meta = meta;
        meta["io.modelcontextprotocol/serverInfo"] = server_info();
        result["_meta"] = meta;
    }
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn rpc_error(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e})
}

fn server_info() -> Value {
    json!({"name": "underpaint", "title": "Underpaint", "version": underpaint_core::VERSION})
}

fn supported() -> Vec<&'static str> {
    let mut v = vec![MODERN];
    v.extend_from_slice(LEGACY);
    v
}

impl Ctx {
    pub fn new(log: Option<PathBuf>) -> Ctx {
        let log = log.and_then(|p| std::fs::OpenOptions::new().create(true).append(true).open(p).ok());
        Ctx { eng: Engine::new(), log, start: Instant::now(), wrote: Default::default() }
    }

    fn record(&mut self, v: Value) {
        if let Some(f) = self.log.as_mut() {
            let _ = writeln!(f, "{}", v);
        }
    }

    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
        let id = msg.get("id").cloned()?;
        if id.is_null() {
            return Some(rpc_error(&Value::Null, -32600, "request id must not be null", None));
        }
        let t0 = Instant::now();
        let meta = msg.pointer("/params/_meta");
        let pv = meta.and_then(|m| m.get("io.modelcontextprotocol/protocolVersion")).and_then(|v| v.as_str());
        let modern = pv.is_some();
        if let Some(v) = pv {
            if v != MODERN {
                return Some(rpc_error(&id, -32022, "Unsupported protocol version", Some(json!({"supported": supported(), "requested": v}))));
            }
            if meta.and_then(|m| m.get("io.modelcontextprotocol/clientCapabilities")).is_none() {
                return Some(rpc_error(&id, -32602, "missing _meta io.modelcontextprotocol/clientCapabilities", None));
            }
        }
        let mut tool_name = String::new();
        let mut summary = json!({});
        let reply = match method.as_str() {
            "initialize" => {
                let asked = msg.pointer("/params/protocolVersion").and_then(|v| v.as_str()).unwrap_or(LEGACY[0]);
                let pv = if LEGACY.contains(&asked) { asked } else { LEGACY[0] };
                summary = json!({"asked": asked, "agreed": pv, "client": msg.pointer("/params/clientInfo").cloned().unwrap_or(Value::Null)});
                rpc_result(
                    &id,
                    json!({
                        "protocolVersion": pv,
                        "capabilities": {"tools": {"listChanged": false}},
                        "serverInfo": server_info(),
                        "instructions": INSTRUCTIONS
                    }),
                    false,
                )
            }
            "server/discover" => rpc_result(
                &id,
                json!({"supportedVersions": supported(), "capabilities": {"tools": {"listChanged": false}}, "instructions": INSTRUCTIONS}),
                true,
            ),
            "ping" => rpc_result(&id, json!({}), modern),
            "tools/list" => rpc_result(&id, json!({"tools": tools()}), modern),
            "resources/list" => rpc_result(&id, json!({"resources": []}), modern),
            "resources/templates/list" => rpc_result(&id, json!({"resourceTemplates": []}), modern),
            "prompts/list" => rpc_result(&id, json!({"prompts": []}), modern),
            "tools/call" => {
                let name = msg.pointer("/params/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                let args = msg.pointer("/params/arguments").cloned().unwrap_or(json!({}));
                tool_name = name.clone();
                let arg_bytes = args.to_string().len();
                match call(self, &name, &args) {
                    Some(out) => {
                        let images = out.content.iter().filter(|c| c["type"] == "image").count();
                        let text_bytes: usize = out.content.iter().filter_map(|c| c["text"].as_str()).map(|t| t.len()).sum();
                        let image_bytes: usize = out.content.iter().filter_map(|c| c["data"].as_str()).map(|t| t.len()).sum();
                        summary = json!({"args": args, "arg_bytes": arg_bytes, "is_error": out.error, "images": images, "text_bytes": text_bytes, "image_b64_bytes": image_bytes,
                            "text_head": out.content.iter().find_map(|c| c["text"].as_str()).map(|t| t.chars().take(400).collect::<String>())});
                        rpc_result(&id, json!({"content": out.content, "isError": out.error}), modern)
                    }
                    None => rpc_error(&id, -32602, &format!("Unknown tool: {}", name), None),
                }
            }
            _ => rpc_error(&id, -32601, &format!("method not found: {}", method), None),
        };
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let at = self.start.elapsed().as_secs_f64();
        self.record(json!({"at_s": (at * 1000.0).round() / 1000.0, "method": method, "id": id, "tool": tool_name, "ms": (ms * 10.0).round() / 10.0, "modern": modern, "detail": summary}));
        Some(reply)
    }
}

pub fn serve(log: Option<PathBuf>) {
    let log = log.or_else(|| std::env::var_os("UNDERPAINT_MCP_LOG").map(PathBuf::from));
    let mut ctx = Ctx::new(log);
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let replies: Vec<Value> = match serde_json::from_str::<Value>(t) {
            Ok(Value::Array(batch)) => batch.iter().filter_map(|m| ctx.handle(m)).collect(),
            Ok(m) => {
                if m.get("id").is_none() {
                    let method = m.get("method").and_then(|v| v.as_str()).unwrap_or("");
                    ctx.record(json!({"at_s": ctx.start.elapsed().as_secs_f64(), "notification": method}));
                }
                ctx.handle(&m).into_iter().collect()
            }
            Err(e) => vec![rpc_error(&Value::Null, -32700, &format!("parse error: {}", e), None)],
        };
        for r in replies {
            let _ = writeln!(stdout, "{}", r);
            let _ = stdout.flush();
        }
    }
}
