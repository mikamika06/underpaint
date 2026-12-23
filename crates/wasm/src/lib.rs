use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use underpaint_core::ast::{self, Doc};
use underpaint_core::doc::Session;
use underpaint_core::export;
use underpaint_core::rtree;
use underpaint_core::Engine;

const MAX_SIDE: f32 = 4096.0;

struct State {
    docs: Vec<Option<Session>>,
    images: HashMap<String, Vec<u8>>,
    fonts: Vec<(String, Vec<u8>)>,
}

thread_local! {
    static ENGINE: Engine = Engine::new();
    static STATE: RefCell<State> = RefCell::new(State { docs: Vec::new(), images: HashMap::new(), fonts: Vec::new() });
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static BIN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_out(bytes: Vec<u8>) {
    OUT.with(|o| *o.borrow_mut() = bytes);
}

fn out_json(v: &Value) {
    set_out(serde_json::to_vec(v).unwrap_or_default());
}

fn fail(msg: impl Into<String>) -> i32 {
    out_json(&json!({"ok": false, "errors": [{"msg": msg.into()}]}));
    0
}

unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(ptr, len)
    }
}

unsafe fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(bytes(ptr, len)).into_owned()
}

fn with_doc<R>(h: u32, f: impl FnOnce(&mut Session, &State) -> R) -> Option<R> {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        let mut sess = st.docs.get_mut(h.wrapping_sub(1) as usize)?.take()?;
        let r = f(&mut sess, &*st);
        st.docs[h as usize - 1] = Some(sess);
        Some(r)
    })
}

fn loader(st: &State) -> impl Fn(&str) -> Result<Vec<u8>, String> + '_ {
    move |src: &str| st.images.get(src).cloned().ok_or_else(|| format!("{}: not loaded (add it with up_image_add)", src))
}

#[no_mangle]
pub extern "C" fn up_alloc(len: usize) -> *mut u8 {
    let mut v: Vec<u8> = Vec::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn up_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

#[no_mangle]
pub extern "C" fn up_out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn up_out_len() -> usize {
    OUT.with(|o| o.borrow().len())
}

#[no_mangle]
pub extern "C" fn up_bin_ptr() -> *const u8 {
    BIN.with(|o| o.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn up_bin_len() -> usize {
    BIN.with(|o| o.borrow().len())
}

#[no_mangle]
pub extern "C" fn up_version() -> i32 {
    out_json(&json!({"version": underpaint_core::VERSION, "format": 2, "embed_fonts": underpaint_core::EMBED_FONTS, "embed_library": underpaint_core::library::embedded(), "embed_icons": underpaint_core::EMBED_ICONS}));
    1
}

fn font_family(data: &[u8]) -> Result<(String, Vec<String>), String> {
    let face = ttf_parser::Face::parse(data, 0).map_err(|e| format!("not a font: {}", e))?;
    let pick = |id: u16| {
        face.names().into_iter().filter(|n| n.name_id == id).find_map(|n| n.to_string())
    };
    let family = pick(16).or_else(|| pick(1)).ok_or("the font has no family name")?;
    let mut faces = Vec::new();
    if let Some(axes) = face.tables().fvar {
        for a in axes.axes {
            faces.push(format!("{}={}..{}", a.tag, a.min_value, a.max_value));
        }
    }
    if faces.is_empty() {
        faces.push(pick(17).or_else(|| pick(2)).unwrap_or_else(|| "Regular".into()));
    }
    Ok((family, faces))
}

#[no_mangle]
pub unsafe extern "C" fn up_font_add(ptr: *const u8, len: usize) -> i32 {
    let data = bytes(ptr, len).to_vec();
    match font_family(&data) {
        Ok((family, faces)) => match ENGINE.with(|eng| eng.text.add_font(data.clone())) {
            Ok(info) => {
                STATE.with(|s| s.borrow_mut().fonts.push((family.clone(), data)));
                out_json(&json!({"ok": true, "family": info.family, "faces": faces, "keys": info.faces}));
                1
            }
            Err(e) => fail(e),
        },
        Err(e) => fail(e),
    }
}

#[no_mangle]
pub unsafe extern "C" fn up_asset(src_ptr: *const u8, src_len: usize, w: f32, h: f32, scale: f32) -> i32 {
    let src = text(src_ptr, src_len);
    if src.starts_with("art:") {
        let k = if scale > 0.0 { scale.min(4.0) } else { 1.0 };
        let pw = ((w.max(1.0) * k).ceil() as u32).min(4096);
        let ph = ((h.max(1.0) * k).ceil() as u32).min(4096);
        return match underpaint_core::art::render_src(&src, pw, ph, k).and_then(|pm| pm.encode_png().map_err(|e| e.to_string())) {
            Ok(png) => {
                let n = png.len();
                BIN.with(|b| *b.borrow_mut() = png);
                out_json(&json!({"ok": true, "src": src, "type": "image/png", "bytes": n}));
                1
            }
            Err(e) => fail(format!("{}: {}", src, e)),
        };
    }
    if src.starts_with("lib:") {
        return match underpaint_core::library::bytes(&src) {
            Some(b) => {
                BIN.with(|o| *o.borrow_mut() = b.to_vec());
                out_json(&json!({"ok": true, "src": src, "type": "image/jpeg", "bytes": b.len()}));
                1
            }
            None => match underpaint_core::library::get(&src) {
                Some(it) => {
                    out_json(&json!({"ok": false, "src": src, "fetch": format!("{}.jpg", it.name), "errors": [{"line": 0, "msg": "library image is not embedded in this build; fetch it and pass it to up_library_add"}]}));
                    0
                }
                None => fail(format!("no library image `{}`; {}", src, underpaint_core::library::hint(&src))),
            },
        };
    }
    fail(format!("{}: only art: and lib: sources come from the core", src))
}

#[no_mangle]
pub unsafe extern "C" fn up_library_add(name_ptr: *const u8, name_len: usize, ptr: *const u8, len: usize) -> i32 {
    let name = text(name_ptr, name_len);
    let data = bytes(ptr, len).to_vec();
    match underpaint_core::image::decode(&data) {
        Ok(img) => {
            underpaint_core::library::register(name.trim_start_matches("lib:").trim_end_matches(".jpg"), data);
            out_json(&json!({"ok": true, "src": name, "w": img.w, "h": img.h}));
            1
        }
        Err(e) => fail(format!("{}: {}", name, e)),
    }
}

#[no_mangle]
pub unsafe extern "C" fn up_image_add(src_ptr: *const u8, src_len: usize, ptr: *const u8, len: usize) -> i32 {
    let src = text(src_ptr, src_len);
    let data = bytes(ptr, len).to_vec();
    match underpaint_core::image::decode(&data) {
        Ok(img) => {
            STATE.with(|s| s.borrow_mut().images.insert(src.clone(), data));
            out_json(&json!({"ok": true, "src": src, "w": img.w, "h": img.h}));
            1
        }
        Err(e) => fail(format!("{}: {}", src, e)),
    }
}

fn parse_source(src: &str) -> (Doc, Vec<ast::ParseError>) {
    let (doc, mut errs) = ast::parse_all(src);
    errs.extend(underpaint_core::expand_kit(&doc).1);
    errs.sort_by_key(|e| e.line);
    (doc, errs)
}

fn shown(d: &Doc) -> std::borrow::Cow<'_, Doc> {
    underpaint_core::expand_kit(d).0
}

fn pages_json(d: &Doc) -> Value {
    Value::Array(d.pages.iter().map(|p| json!({"id": p.id, "name": p.name, "frames": p.children.iter().map(|f| f.id).collect::<Vec<_>>()})).collect())
}

fn undo_state(s: &Session) -> Value {
    json!({"can_undo": s.can_undo(), "can_redo": s.can_redo()})
}

#[no_mangle]
pub unsafe extern "C" fn up_doc_open(ptr: *const u8, len: usize) -> u32 {
    let src = text(ptr, len);
    let (doc, errs) = parse_source(&src);
    if !errs.is_empty() {
        let list: Vec<Value> = errs.iter().map(|e| json!({"line": e.line, "msg": e.msg})).collect();
        out_json(&json!({"ok": false, "pages": [], "errors": list}));
        return 0;
    }
    let pages = pages_json(&doc);
    let h = STATE.with(|s| {
        let mut st = s.borrow_mut();
        st.docs.push(Some(Session::new(doc)));
        st.docs.len() as u32
    });
    out_json(&json!({"ok": true, "handle": h, "pages": pages, "errors": []}));
    h
}

#[no_mangle]
pub extern "C" fn up_doc_close(h: u32) -> i32 {
    STATE.with(|s| {
        let mut st = s.borrow_mut();
        match st.docs.get_mut(h.wrapping_sub(1) as usize) {
            Some(slot) if slot.is_some() => {
                *slot = None;
                1
            }
            _ => 0,
        }
    })
}

fn no_doc(h: u32) -> i32 {
    fail(format!("no open document with handle {}", h))
}

#[no_mangle]
pub unsafe extern "C" fn up_doc_apply(h: u32, ptr: *const u8, len: usize) -> i32 {
    let src = text(ptr, len);
    let v: Value = match serde_json::from_str(&src) {
        Ok(v) => v,
        Err(e) => return fail(format!("ops are not JSON: {}", e)),
    };
    let (ops, merge) = match &v {
        Value::Array(a) => (a.clone(), None),
        Value::Object(o) => match o.get("ops") {
            Some(Value::Array(a)) => (a.clone(), o.get("merge").and_then(|m| m.as_str()).map(|s| s.to_string())),
            _ => (vec![v.clone()], None),
        },
        _ => return fail("ops are a JSON array, or {\"ops\": [...], \"merge\": \"key\"}"),
    };
    let r = with_doc(h, |s, _| match s.apply(&ops, merge.as_deref()) {
        Ok(a) => {
            let mut j = a.to_json();
            j["ok"] = json!(true);
            j["errors"] = json!([]);
            j["pages"] = pages_json(&s.doc);
            j["undo"] = undo_state(s);
            out_json(&j);
            1
        }
        Err(errs) => {
            out_json(&json!({"ok": false, "changed": [], "created": [], "removed": [], "errors": errs.iter().map(|e| e.to_json()).collect::<Vec<_>>(), "undo": undo_state(s)}));
            0
        }
    });
    r.unwrap_or_else(|| no_doc(h))
}

fn step(h: u32, undo: bool) -> i32 {
    with_doc(h, |s, _| {
        let did = if undo { s.undo() } else { s.redo() };
        out_json(&json!({"ok": did, "can_undo": s.can_undo(), "can_redo": s.can_redo(), "pages": pages_json(&s.doc)}));
        did as i32
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub extern "C" fn up_doc_undo(h: u32) -> i32 {
    step(h, true)
}

#[no_mangle]
pub extern "C" fn up_doc_redo(h: u32) -> i32 {
    step(h, false)
}

#[no_mangle]
pub unsafe extern "C" fn up_doc_replace(h: u32, ptr: *const u8, len: usize) -> i32 {
    let src = text(ptr, len);
    let (doc, errs) = parse_source(&src);
    with_doc(h, |s, _| {
        if !errs.is_empty() {
            let list: Vec<Value> = errs.iter().map(|e| json!({"line": e.line, "msg": e.msg})).collect();
            out_json(&json!({"ok": false, "new": [], "removed": [], "errors": list}));
            return 0;
        }
        let r = s.replace_doc(doc);
        out_json(&json!({"ok": true, "new": r.new, "removed": r.removed, "errors": [], "pages": pages_json(&s.doc), "undo": undo_state(s)}));
        1
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub extern "C" fn up_doc_text(h: u32) -> i32 {
    with_doc(h, |s, _| {
        set_out(ast::print_doc(&s.doc).into_bytes());
        1
    })
    .unwrap_or_else(|| no_doc(h))
}

fn kit_library(own: &Doc) -> Value {
    let full = shown(own);
    let base = ast::parse_all(underpaint_core::kit::text()).0;
    let rank = |name: &str| base.tokens.items.iter().position(|t| t.name == name).unwrap_or(usize::MAX);
    let mut lib = Doc::default();
    lib.tokens.modes = full.tokens.modes.clone();
    lib.tokens.items = full.tokens.items.iter().filter(|t| !own.tokens.items.iter().any(|o| o.name == t.name)).cloned().collect();
    lib.tokens.items.sort_by_key(|t| rank(&t.name));
    lib.styles.items = full.styles.items.iter().filter(|s| !own.styles.items.iter().any(|o| o.name == s.name)).cloned().collect();
    lib.components = full.components.iter().filter(|c| !own.components.iter().any(|o| o.name == c.name)).cloned().collect();
    ast::doc_to_json(&lib)
}

#[no_mangle]
pub extern "C" fn up_doc_library(h: u32) -> i32 {
    with_doc(h, |s, _| {
        out_json(&kit_library(&s.doc));
        1
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub extern "C" fn up_doc_json(h: u32) -> i32 {
    with_doc(h, |s, _| {
        out_json(&ast::doc_to_json(&s.doc));
        1
    })
    .unwrap_or_else(|| no_doc(h))
}

fn find_scene_node(fs: &rtree::FrameScene, id: u32, sub: Option<&str>) -> Option<usize> {
    fs.scene.nodes.iter().position(|n| n.el.id == id && n.sub.as_deref() == sub && (sub.is_some() || !n.el.inner))
}

#[no_mangle]
pub unsafe extern "C" fn up_doc_node(h: u32, id: u32, sub_ptr: *const u8, sub_len: usize) -> i32 {
    let sub = text(sub_ptr, sub_len);
    let sub = if sub.is_empty() { None } else { Some(sub) };
    with_doc(h, |s, st| {
        let d = &*shown(&s.doc);
        if let Some(pi) = d.page_index(id) {
            let p = &d.pages[pi];
            out_json(&json!({"ok": true, "id": id, "kind": "page", "name": p.name, "props": p.props.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(), "children": p.children.iter().map(|c| c.id).collect::<Vec<_>>()}));
            return 1;
        }
        let Some(n) = d.node(id) else { return fail(format!("no node with id {}", id)) };
        let mut j = ast::node_to_json(n);
        j["children"] = json!(n.children.iter().map(|c| c.id).collect::<Vec<_>>());
        j["ok"] = json!(true);
        j["sub"] = json!(sub);
        j["parent"] = json!(d.parent_id(id));
        j["path"] = json!(d.path_of(id));
        j["page"] = json!(d.page_of(id).map(|pi| d.pages[pi].id));
        let tokens = underpaint_core::model::token_map(d, None);
        let resolved: serde_json::Map<String, Value> = n.props.iter().map(|(k, v)| (k.clone(), json!(underpaint_core::model::subst_tokens(&tokens, v)))).collect();
        j["resolved"] = Value::Object(resolved);
        j["box"] = Value::Null;
        if let Some((pi, fi)) = d.frame_of(id) {
            ENGINE.with(|eng| {
                let ld = loader(st);
                let scenes = rtree::frame_scenes(eng, d, pi, Some(fi), None, &ld);
                if let Some(fs) = scenes.first() {
                    if let Some(k) = find_scene_node(fs, id, sub.as_deref()) {
                        let sn = &fs.scene.nodes[k];
                        let r = sn.rect;
                        j["box"] = json!([fs.x + r.x, fs.y + r.y, r.w, r.h]);
                        j["scene_path"] = json!(sn.path);
                        if let Some(t) = &sn.text {
                            j["text_lines"] = json!(t.lines.len());
                        }
                    }
                }
            });
        }
        out_json(&j);
        1
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub unsafe extern "C" fn up_render_tree(h: u32, page: u32, mode_ptr: *const u8, mode_len: usize) -> i32 {
    let mode = text(mode_ptr, mode_len);
    let mode = if mode.is_empty() { None } else { Some(mode) };
    with_doc(h, |s, st| {
        ENGINE.with(|eng| {
            let ld = loader(st);
            match rtree::render_tree(eng, &shown(&s.doc), page, mode.as_deref(), &ld) {
                Ok(t) => {
                    set_out(t.into_bytes());
                    1
                }
                Err(e) => fail(e),
            }
        })
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub unsafe extern "C" fn up_glyph_path(font_ptr: *const u8, font_len: usize, gid: u32) -> i32 {
    let key = text(font_ptr, font_len);
    ENGINE.with(|eng| match rtree::glyph_path(eng, &key, gid as u16) {
        Some(d) => {
            set_out(d.into_bytes());
            1
        }
        None => {
            set_out(Vec::new());
            0
        }
    })
}

fn frame_for(d: &Doc, id: u32) -> Option<(usize, usize)> {
    d.frame_of(id).or_else(|| d.page_index(id).filter(|&pi| !d.pages[pi].children.is_empty()).map(|pi| (pi, 0)))
}

#[no_mangle]
pub extern "C" fn up_render_png(h: u32, node: u32, scale: f32) -> i32 {
    with_doc(h, |s, st| {
        let d = &*shown(&s.doc);
        let Some((pi, fi)) = frame_for(d, node) else { return fail(format!("no node with id {} on a page", node)) };
        ENGINE.with(|eng| {
            let ld = loader(st);
            let scenes = rtree::frame_scenes(eng, d, pi, Some(fi), None, &ld);
            let Some(fs) = scenes.first() else { return fail("nothing to render") };
            let scene = &fs.scene;
            let side = scene.w.max(scene.h).max(1.0);
            let want = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
            let sc = eng.fit_scale(scene, want.min(MAX_SIDE / side));
            let inner = if node == fs.id || d.page_index(node).is_some() { None } else { find_scene_node(fs, node, None) };
            let pm = match inner.and_then(|k| eng.render_node(scene, k, sc)) {
                Some(p) => p,
                None => eng.render(scene, sc, None),
            };
            let png = underpaint_core::image::encode_png(&pm);
            out_json(&json!({"ok": true, "w": pm.width(), "h": pm.height(), "scale": sc, "bytes": png.len()}));
            BIN.with(|b| *b.borrow_mut() = png);
            1
        })
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub extern "C" fn up_check(h: u32, node: u32) -> i32 {
    with_doc(h, |s, st| {
        let d = &*shown(&s.doc);
        let Some((pi, fi)) = frame_for(d, node) else { return fail(format!("no node with id {} on a page", node)) };
        ENGINE.with(|eng| {
            let ld = loader(st);
            let scenes = rtree::frame_scenes(eng, d, pi, Some(fi), None, &ld);
            let Some(fs) = scenes.first() else { return fail("nothing to check") };
            let report = eng.check(&fs.scene);
            let mut j = report.to_json();
            if let Some(arr) = j["defects"].as_array_mut() {
                for def in arr.iter_mut() {
                    let path = def["path"].as_str().unwrap_or("").to_string();
                    if let Some(sn) = fs.scene.nodes.iter().find(|n| n.path == path) {
                        def["node"] = json!({"id": sn.el.id, "sub": sn.sub});
                    }
                    if let Some(r) = def["rect"].as_array_mut() {
                        if r.len() == 4 {
                            r[0] = json!(r[0].as_f64().unwrap_or(0.0) + fs.x as f64);
                            r[1] = json!(r[1].as_f64().unwrap_or(0.0) + fs.y as f64);
                        }
                    }
                }
            }
            j["frame"] = json!(fs.id);
            j["origin"] = json!([fs.x, fs.y]);
            out_json(&j);
            1
        })
    })
    .unwrap_or_else(|| no_doc(h))
}

#[no_mangle]
pub unsafe extern "C" fn up_export_code(h: u32, screen: u32, target_ptr: *const u8, target_len: usize) -> i32 {
    let want = text(target_ptr, target_len);
    let inline = want == "html-inline";
    let Some(target) = export::Target::parse(if inline { "html" } else { &want }) else { return fail(format!("unknown export target `{}`", want)) };
    with_doc(h, |s, st| {
        let d = &s.doc;
        let (page, only) = match (d.page_index(screen), d.frame_of(screen)) {
            (Some(pi), _) => (pi, None),
            (None, Some((pi, fi))) => (pi, Some(fi)),
            _ => return fail(format!("no node with id {} on a page", screen)),
        };
        ENGINE.with(|eng| {
            let ld = loader(st);
            let (loaded, _) = eng.parse_with_all(&ast::print_doc(d), None, &|p| Err(format!("{}: files are not available in the browser", p.display())));
            let scenes = rtree::frame_scenes(eng, &loaded.doc, page, only, None, &ld);
            let input = export::Input { engine: eng, loaded: &loaded, scenes: scenes.iter().map(|f| &f.scene).collect(), load: Some(&ld) };
            let opts = export::Options { inline_assets: inline, ..Default::default() };
            match export::export(&input, target, &opts) {
                Ok(files) => {
                    let mut texts = serde_json::Map::new();
                    let mut binary = serde_json::Map::new();
                    for f in files {
                        match f.data {
                            export::Data::Text(t) => texts.insert(f.path, Value::String(t)),
                            export::Data::Bytes(b) => binary.insert(f.path, Value::String(underpaint_core::image::b64_encode(&b))),
                        };
                    }
                    let (fonts, photos) = export::assets::pending(&input);
                    out_json(&json!({"ok": true, "files": texts, "binary": binary, "need": {"fonts": fonts, "library": photos, "icons": underpaint_core::icons::phosphor_missing()}}));
                    1
                }
                Err(e) => fail(e),
            }
        })
    })
    .unwrap_or_else(|| no_doc(h))
}

fn icon_svg(i: &underpaint_core::icons::Icon) -> String {
    let style = if i.outline { "fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"" } else { "fill=\"currentColor\"" };
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {v} {v}\" {style}>{}</svg>", i.svg, v = i.view, style = style)
}

#[no_mangle]
pub unsafe extern "C" fn up_icons(q_ptr: *const u8, q_len: usize, limit: usize) -> i32 {
    use underpaint_core::icons;
    let q = text(q_ptr, q_len);
    let q = q.trim();
    let limit = if limit == 0 { 200 } else { limit.min(2000) };
    let names: Vec<String> = match q {
        "" | "lucide:" => icons::names(),
        "ph:" => icons::phosphor_names(),
        _ => icons::search(q, limit).into_iter().map(|h| h.name).collect(),
    };
    let list: Vec<Value> = names
        .iter()
        .take(limit)
        .filter_map(|n| icons::lookup(n))
        .map(|i| json!({"name": i.name, "set": i.set.prefix(), "svg": icon_svg(i), "tags": icons::tags(&i.name).unwrap_or_default().split(' ').filter(|t| !t.is_empty()).take(6).collect::<Vec<_>>()}))
        .collect();
    out_json(&Value::Array(list));
    1
}

#[no_mangle]
pub unsafe extern "C" fn up_images(q_ptr: *const u8, q_len: usize) -> i32 {
    let q = text(q_ptr, q_len);
    let list: Vec<Value> = underpaint_core::library::search(&q)
        .into_iter()
        .map(|i| json!({"src": format!("lib:{}", i.name), "w": i.w, "h": i.h, "tags": i.tags, "alt": i.alt}))
        .collect();
    out_json(&Value::Array(list));
    1
}

#[no_mangle]
pub extern "C" fn up_kit_list() -> i32 {
    use underpaint_core::kit;
    out_json(&json!({
        "themes": kit::themes().into_iter().map(|(name, about)| json!({"name": name, "about": about})).collect::<Vec<_>>(),
        "components": kit::components(),
    }));
    1
}

#[no_mangle]
pub unsafe extern "C" fn up_icons_add(ptr: *const u8, len: usize) -> i32 {
    match underpaint_core::icons::add_phosphor(bytes(ptr, len).to_vec()) {
        Ok(count) => {
            out_json(&json!({"ok": true, "count": count}));
            1
        }
        Err(e) => fail(e),
    }
}

#[no_mangle]
pub extern "C" fn up_icons_missing() -> i32 {
    underpaint_core::icons::phosphor_missing() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn out() -> Value {
        OUT.with(|o| serde_json::from_slice(&o.borrow()).unwrap())
    }

    fn text_of(h: u32) -> String {
        assert_eq!(up_doc_text(h), 1);
        OUT.with(|o| String::from_utf8(o.borrow().clone()).unwrap())
    }

    #[test]
    fn kit_is_drawn_but_never_written_into_the_document() {
        let src = include_str!("../../../kit/showcase/06-sleep.up");
        let h = unsafe { up_doc_open(src.as_ptr(), src.len()) };
        assert_ne!(h, 0, "{}", out());
        let original = text_of(h);
        assert!(!original.contains("component ") && !original.contains("tokens"));
        assert_eq!(up_render_png(h, out_frame(h), 1.0), 1);
        let ops = r##"[{"op":"set","id":2,"props":{"name":"Renamed"}}]"##;
        unsafe { up_doc_apply(h, ops.as_ptr(), ops.len()) };
        assert!(!text_of(h).contains("component "));
        up_doc_undo(h);
        assert_eq!(text_of(h), original);
        let target = "html";
        assert_eq!(unsafe { up_export_code(h, out_frame(h), target.as_ptr(), target.len()) }, 1, "{}", out());
        assert_eq!(text_of(h), original);
        assert_eq!(unsafe { up_doc_replace(h, src.as_ptr(), src.len()) }, 1);
        assert_eq!(text_of(h), original);
        up_doc_close(h);
    }

    #[test]
    fn the_library_lists_only_what_the_kit_adds() {
        let src = "use \"underpaint:kit/sage\"\ntokens\n  accent #FF0000\nscreen A w=100 h=100\n  Badge \"x\"\n";
        let h = unsafe { up_doc_open(src.as_ptr(), src.len()) };
        assert_ne!(h, 0, "{}", out());
        assert_eq!(up_doc_library(h), 1);
        let lib = out();
        assert_eq!(lib["components"].as_array().unwrap().len(), 34);
        let tokens = lib["tokens"]["items"].as_array().unwrap();
        assert!(tokens.iter().any(|t| t["name"] == "surface" && t["values"][0] == "#FFFFFF"));
        assert!(!tokens.iter().any(|t| t["name"] == "accent"));
        assert_eq!(tokens[0]["name"], "bg");
        assert_eq!(lib["tokens"]["modes"].as_array().unwrap().len(), 2);
        assert!(lib["styles"]["items"].as_array().unwrap().iter().any(|s| s["name"] == "headline"));
        up_doc_close(h);
    }

    fn out_frame(h: u32) -> u32 {
        STATE.with(|s| s.borrow().docs[h as usize - 1].as_ref().unwrap().doc.pages[0].children[0].id)
    }
}
