use underpaint_core::{pick_scene, Engine};
use serde_json::{json, Value};
use std::cell::RefCell;

const MAX_SIDE: f32 = 4096.0;

thread_local! {
    static ENGINE: Engine = Engine::new();
    static JSON_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static IMG_OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[no_mangle]
pub extern "C" fn ml_alloc(len: usize) -> *mut u8 {
    let mut v: Vec<u8> = Vec::with_capacity(len.max(1));
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

#[no_mangle]
pub unsafe extern "C" fn ml_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
    }
}

#[no_mangle]
pub unsafe extern "C" fn ml_run(src_ptr: *const u8, src_len: usize, scale: f32, overlay: u32, screen: u32, rgba: u32) -> *const u8 {
    let bytes = if src_ptr.is_null() || src_len == 0 { &[][..] } else { std::slice::from_raw_parts(src_ptr, src_len) };
    let src = String::from_utf8_lossy(bytes);
    let (out, img) = ENGINE.with(|eng| run(eng, &src, scale, overlay != 0, screen as usize, rgba != 0));
    IMG_OUT.with(|p| *p.borrow_mut() = img);
    JSON_OUT.with(|j| {
        let mut j = j.borrow_mut();
        *j = serde_json::to_vec(&out).unwrap_or_default();
        j.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn ml_out_len() -> usize {
    JSON_OUT.with(|j| j.borrow().len())
}

#[no_mangle]
pub extern "C" fn ml_img_ptr() -> *const u8 {
    IMG_OUT.with(|p| p.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn ml_img_len() -> usize {
    IMG_OUT.with(|p| p.borrow().len())
}

fn run(eng: &Engine, src: &str, scale: f32, overlay: bool, screen: usize, rgba: bool) -> (Value, Vec<u8>) {
    let loaded = match eng.parse(src, None) {
        Ok(l) => l,
        Err(e) => return (json!({"error": {"line": e.line, "msg": e.msg}, "screens": []}), Vec::new()),
    };
    let scenes = eng.scenes(&loaded);
    let names: Vec<&str> = scenes.iter().map(|s| s.name.as_str()).collect();
    let idx = if screen < scenes.len() { screen } else { 0 };
    let scene = match pick_scene(&scenes[idx..], None) {
        Ok(s) => s,
        Err(msg) => return (json!({"error": {"line": 0, "msg": msg}, "screens": names}), Vec::new()),
    };
    let report = eng.check(scene);
    let side = scene.w.max(scene.h).max(1.0);
    let want = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let s = want.min(MAX_SIDE / side);
    let pm = eng.render(scene, s, if overlay { Some(&report) } else { None });
    let (pw, ph) = (pm.width(), pm.height());
    let img = if rgba {
        pm.pixels().iter().flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        }).collect()
    } else {
        underpaint_core::image::encode_png(&pm)
    };
    let out = json!({
        "screens": names,
        "screen": idx,
        "scale": s,
        "px": [pw, ph],
        "report": report.to_json(),
    });
    (out, img)
}
