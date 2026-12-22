include!(concat!(env!("OUT_DIR"), "/embedded.rs"));

pub fn editor_file(path: &str) -> Option<&'static [u8]> {
    let p = path.trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    EDITOR.iter().find(|(n, _)| *n == p).map(|(_, b)| *b)
}

pub fn has_editor() -> bool {
    EDITOR.iter().any(|(n, _)| *n == "index.html")
}

pub fn mime(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ico" => "image/x-icon",
        "txt" | "md" | "up" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}
