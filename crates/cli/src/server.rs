use crate::{doc, embed, Args};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use underpaint_core::Engine;

const POLL: Duration = Duration::from_millis(150);
const MAX_BODY: usize = 64 << 20;
const ASSET_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "svg", "ttf", "otf", "woff", "woff2"];
const SKIP_DIRS: &[&str] = &["node_modules", "target", "export", "dist", "build"];

struct Shared {
    root: PathBuf,
    port: u16,
    clients: Mutex<Vec<Sender<String>>>,
    live_clients: AtomicUsize,
    activity: Mutex<Instant>,
    ours: Mutex<HashMap<String, u64>>,
    files: Mutex<HashMap<String, (u128, u64)>>,
}

impl Shared {
    fn touch(&self) {
        if let Ok(mut a) = self.activity.lock() {
            *a = Instant::now();
        }
    }
    fn broadcast(&self, msg: &str) {
        if let Ok(mut c) = self.clients.lock() {
            c.retain(|tx| tx.send(msg.to_string()).is_ok());
        }
    }
}

pub fn lock_dir() -> PathBuf {
    std::env::temp_dir().join("underpaint-servers")
}

fn lock_path(root: &Path) -> PathBuf {
    lock_dir().join(format!("{:016x}.json", doc::fnv(root.to_string_lossy().as_bytes())))
}

fn canonical_dir(p: &Path) -> Result<(PathBuf, Option<String>), String> {
    let abs = std::fs::canonicalize(p).map_err(|e| format!("{}: {}", p.display(), e))?;
    if abs.is_dir() {
        Ok((abs, None))
    } else {
        let dir = abs.parent().map(|d| d.to_path_buf()).ok_or("the file has no folder")?;
        let name = abs.file_name().map(|n| n.to_string_lossy().to_string());
        Ok((dir, name))
    }
}

fn http_get(port: u16, path: &str, timeout: Duration) -> Option<(u16, Vec<u8>)> {
    let addr: SocketAddr = format!("127.0.0.1:{}", port).parse().ok()?;
    let mut s = TcpStream::connect_timeout(&addr, timeout).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.set_write_timeout(Some(timeout)).ok()?;
    write!(s, "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", path, port).ok()?;
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).ok()?;
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&buf[..split]).to_string();
    let code = head.split_whitespace().nth(1)?.parse().ok()?;
    Some((code, buf[split + 4..].to_vec()))
}

pub fn find_running(root: &Path) -> Option<u16> {
    let lp = lock_path(root);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&lp).ok()?).ok()?;
    let port = v["port"].as_u64()? as u16;
    match http_get(port, "/api/info", Duration::from_millis(800)) {
        Some((200, body)) => {
            let info: Value = serde_json::from_slice(&body).ok()?;
            if info["app"] == "underpaint" && info["root"].as_str() == Some(&root.to_string_lossy()) {
                return Some(port);
            }
            None
        }
        _ => {
            let _ = std::fs::remove_file(&lp);
            None
        }
    }
}

fn url_for(port: u16, file: Option<&str>) -> String {
    match file {
        Some(f) => format!("http://127.0.0.1:{}/?file={}", port, pct(f)),
        None => format!("http://127.0.0.1:{}/", port),
    }
}

pub fn ensure_background(path: &Path) -> Result<(String, bool), String> {
    let (root, file) = canonical_dir(path)?;
    if let Some(port) = find_running(&root) {
        return Ok((url_for(port, file.as_deref()), false));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("open").arg(&root).arg("--serve").arg("--idle-exit").arg("120").arg("--quiet");
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x00000008 | 0x00000200);
    }
    let mut child = cmd.spawn().map_err(|e| format!("could not start the editor server: {}", e))?;
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(8) {
        if let Some(port) = find_running(&root) {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
            return Ok((url_for(port, file.as_deref()), true));
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!("the editor server exited at once ({})", status));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err("the editor server did not start within 8 s".into())
}

fn pct(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{:02X}", b));
        }
    }
    o
}

fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query(target: &str) -> (String, HashMap<String, String>) {
    let (p, q) = target.split_once('?').unwrap_or((target, ""));
    let mut m = HashMap::new();
    for kv in q.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        m.insert(unpct(k), unpct(v));
    }
    (unpct(p), m)
}

fn is_private(part: &std::ffi::OsStr) -> bool {
    part.to_str().map(|s| s.eq_ignore_ascii_case(crate::seen::DIR)).unwrap_or(false)
}

fn safe_rel(rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel.trim_start_matches('/'));
    if rel.is_empty() || p.is_absolute() {
        return None;
    }
    for c in p.components() {
        match c {
            Component::Normal(n) if is_private(n) => return None,
            Component::Normal(_) => {}
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(p.to_path_buf())
}

fn resolve_in(root: &Path, rel: &str) -> Option<PathBuf> {
    let p = root.join(safe_rel(rel)?);
    let parent = p.parent()?;
    let cp = std::fs::canonicalize(parent).ok()?;
    if !cp.starts_with(root) || cp.strip_prefix(root).ok()?.components().any(|c| is_private(c.as_os_str())) {
        return None;
    }
    Some(cp.join(p.file_name()?))
}

fn list_files(root: &Path) -> Vec<(String, u128, u64)> {
    fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<(String, u128, u64)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            if md.is_dir() {
                if depth < 4 && !SKIP_DIRS.contains(&name.as_str()) {
                    walk(root, &p, depth + 1, out);
                }
            } else if name.ends_with(".up") {
                let rel = p.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or(name.clone());
                let mt = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0);
                out.push((rel, mt, md.len()));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, 0, &mut out);
    out.sort();
    out
}

fn files_json(list: &[(String, u128, u64)]) -> Value {
    json!(list.iter().map(|(p, mt, len)| json!({"path": p, "size": len, "mtime_ms": (*mt / 1_000_000) as u64})).collect::<Vec<_>>())
}

fn poller(sh: Arc<Shared>) {
    loop {
        std::thread::sleep(POLL);
        let list = list_files(&sh.root);
        let mut changed = Vec::new();
        let mut set_changed = false;
        {
            let Ok(mut known) = sh.files.lock() else { continue };
            for (p, mt, len) in &list {
                match known.get(p) {
                    Some(&(m0, l0)) if m0 == *mt && l0 == *len => {}
                    Some(_) => changed.push(p.clone()),
                    None => {
                        set_changed = true;
                        changed.push(p.clone());
                    }
                }
            }
            if known.len() != list.len() || known.keys().any(|k| !list.iter().any(|(p, _, _)| p == k)) {
                set_changed = true;
            }
            known.clear();
            for (p, mt, len) in &list {
                known.insert(p.clone(), (*mt, *len));
            }
        }
        for p in changed {
            let Ok(text) = std::fs::read_to_string(sh.root.join(&p)) else { continue };
            let h = doc::fnv(text.as_bytes());
            let by = match sh.ours.lock() {
                Ok(mut ours) => {
                    if ours.get(&p) == Some(&h) {
                        ours.remove(&p);
                        "editor"
                    } else {
                        "agent"
                    }
                }
                Err(_) => "agent",
            };
            sh.broadcast(&json!({"type": "changed", "path": p, "text": text, "by": by}).to_string());
        }
        if set_changed {
            sh.broadcast(&json!({"type": "files", "files": files_json(&list)}).to_string());
        }
    }
}

struct Req {
    method: String,
    path: String,
    q: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn read_req(s: &mut TcpStream) -> Option<Req> {
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut headers = HashMap::new();
    let mut total = 0;
    loop {
        let mut h = String::new();
        let n = r.read_line(&mut h).ok()?;
        total += n;
        if n == 0 || total > 65536 {
            return None;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if len > MAX_BODY {
        return None;
    }
    let mut body = vec![0; len];
    r.read_exact(&mut body).ok()?;
    let (path, q) = query(&target);
    Some(Req { method, path, q, headers, body })
}

fn send(s: &mut TcpStream, code: u16, ctype: &str, body: &[u8], cache: bool) {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: {}\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        code,
        reason,
        ctype,
        body.len(),
        if cache { "no-cache" } else { "no-store" }
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}

fn send_json(s: &mut TcpStream, code: u16, v: &Value) {
    send(s, code, "application/json", v.to_string().as_bytes(), false);
}

fn host_ok(req: &Req, port: u16) -> bool {
    let Some(h) = req.headers.get("host") else { return true };
    let ok = [format!("127.0.0.1:{}", port), format!("localhost:{}", port), format!("[::1]:{}", port)];
    if !ok.iter().any(|o| o == h) {
        return false;
    }
    if req.method != "GET" {
        if let Some(origin) = req.headers.get("origin") {
            return ok.iter().any(|o| origin == &format!("http://{}", o));
        }
    }
    true
}

thread_local! {
    static ENGINE: Engine = Engine::new();
}

fn serve_events(s: &mut TcpStream, sh: &Arc<Shared>) {
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: keep-alive\r\nX-Accel-Buffering: no\r\n\r\n";
    if s.write_all(head.as_bytes()).is_err() {
        return;
    }
    let (tx, rx): (Sender<String>, Receiver<String>) = channel();
    let list = list_files(&sh.root);
    let hello = json!({"type": "hello", "root": sh.root.to_string_lossy(), "files": files_json(&list)});
    if write!(s, "retry: 1000\ndata: {}\n\n", hello).is_err() {
        return;
    }
    if let Ok(mut c) = sh.clients.lock() {
        c.push(tx);
    }
    sh.live_clients.fetch_add(1, Ordering::SeqCst);
    loop {
        let r = match rx.recv_timeout(Duration::from_secs(15)) {
            Ok(m) => write!(s, "data: {}\n\n", m),
            Err(RecvTimeoutError::Timeout) => write!(s, ": ping\n\n"),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if r.is_err() || s.flush().is_err() {
            break;
        }
    }
    sh.live_clients.fetch_sub(1, Ordering::SeqCst);
    sh.touch();
}

fn asset(sh: &Shared, src: &str) -> Option<(Vec<u8>, &'static str)> {
    if let Some(name) = src.strip_prefix("font:") {
        let n = name.to_ascii_lowercase();
        if n == "inter" || n == "intervariable.ttf" || n.starts_with("inter@") {
            return Some((underpaint_core::text::FONT_DATA.to_vec(), "font/ttf"));
        }
        return None;
    }
    if src.contains(':') && !src.starts_with("./") {
        return None;
    }
    let p = resolve_in(&sh.root, src)?;
    let data = std::fs::read(&p).ok()?;
    Some((data, embed::mime(src)))
}

fn load_for(eng: &Engine, sh: &Shared, rel: &str) -> Result<(PathBuf, underpaint_core::Loaded), String> {
    let p = resolve_in(&sh.root, rel).ok_or("bad path")?;
    let f = p.to_string_lossy().to_string();
    let (_, l) = doc::load(eng, &f).map_err(|(src, errs)| errs.iter().map(|e| e.show(rel, Some(&src))).collect::<Vec<_>>().join("\n"))?;
    Ok((p, l))
}

fn route(mut s: TcpStream, sh: Arc<Shared>) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let Some(req) = read_req(&mut s) else { return };
    sh.touch();
    if !host_ok(&req, sh.port) {
        send(&mut s, 403, "text/plain", b"forbidden host or origin", false);
        return;
    }
    let path = req.path.as_str();
    match (req.method.as_str(), path) {
        ("GET", "/api/info") => send_json(
            &mut s,
            200,
            &json!({"app": "underpaint", "version": underpaint_core::VERSION, "root": sh.root.to_string_lossy(), "pid": std::process::id(), "port": sh.port, "editor": embed::has_editor()}),
        ),
        ("GET", "/api/files") => send_json(&mut s, 200, &json!({"root": sh.root.to_string_lossy(), "files": files_json(&list_files(&sh.root))})),
        ("GET", "/api/file") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            match resolve_in(&sh.root, &rel).and_then(|p| std::fs::read(p).ok()) {
                Some(b) => send(&mut s, 200, "text/plain; charset=utf-8", &b, false),
                None => send_json(&mut s, 404, &json!({"error": format!("no file {}", rel)})),
            }
        }
        ("PUT", "/api/file") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            if !(rel.ends_with(".up") || rel.ends_with(".json")) {
                send_json(&mut s, 400, &json!({"error": "only .up and .json files can be written"}));
                return;
            }
            let Some(p) = resolve_in(&sh.root, &rel) else {
                send_json(&mut s, 400, &json!({"error": "bad path"}));
                return;
            };
            if std::str::from_utf8(&req.body).is_err() {
                send_json(&mut s, 400, &json!({"error": "body must be UTF-8 text"}));
                return;
            }
            if let Ok(mut ours) = sh.ours.lock() {
                ours.insert(rel.trim_start_matches('/').to_string(), doc::fnv(&req.body));
            }
            match doc::write_atomic(&p, &req.body) {
                Ok(()) => send_json(&mut s, 200, &json!({"ok": true, "path": rel, "bytes": req.body.len()})),
                Err(e) => send_json(&mut s, 500, &json!({"error": e.to_string()})),
            }
        }
        ("PUT", "/api/asset") => {
            let rel = req.q.get("path").or_else(|| req.q.get("src")).cloned().unwrap_or_default();
            let ext = Path::new(&rel).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !ASSET_EXTS.contains(&ext.as_str()) {
                send_json(&mut s, 400, &json!({"error": format!("only {} files can be stored", ASSET_EXTS.join(", "))}));
                return;
            }
            if req.body.is_empty() {
                send_json(&mut s, 400, &json!({"error": "empty body"}));
                return;
            }
            if let Some(dir) = safe_rel(&rel).and_then(|r| sh.root.join(r).parent().map(|d| d.to_path_buf())) {
                let _ = std::fs::create_dir_all(dir);
            }
            let Some(p) = resolve_in(&sh.root, &rel) else {
                send_json(&mut s, 400, &json!({"error": "bad path"}));
                return;
            };
            match doc::write_atomic(&p, &req.body) {
                Ok(()) => send_json(&mut s, 200, &json!({"ok": true, "path": rel.trim_start_matches('/'), "bytes": req.body.len()})),
                Err(e) => send_json(&mut s, 500, &json!({"error": e.to_string()})),
            }
        }
        ("GET", "/api/events") => serve_events(&mut s, &sh),
        ("GET", "/api/asset") => {
            let src = req.q.get("src").cloned().unwrap_or_default();
            match asset(&sh, &src) {
                Some((b, m)) => send(&mut s, 200, m, &b, true),
                None => send_json(&mut s, 404, &json!({"error": format!("no asset {}", src)})),
            }
        }
        ("GET", "/api/render") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            let scale: f32 = req.q.get("scale").and_then(|v| v.parse().ok()).unwrap_or(1.0f32).clamp(0.1, 4.0);
            let overlay = req.q.get("overlay").map(|v| v == "1" || v == "true").unwrap_or(false);
            let res = ENGINE.with(|eng| -> Result<Vec<u8>, String> {
                let (_, l) = load_for(eng, &sh, &rel)?;
                let scenes = doc::scenes(eng, &l, None);
                let (list, _) = doc::pick_view(&l, &scenes, req.q.get("page").map(|s| s.as_str()), req.q.get("screen").map(|s| s.as_str()))?;
                let reports: Vec<_> = if overlay { list.iter().map(|s| eng.check_loaded(&l, s, None)).collect() } else { Vec::new() };
                let pm = if list.len() == 1 && req.q.get("board").is_none() {
                    eng.render(list[0], scale, reports.first())
                } else {
                    doc::board(eng, &list, if overlay { Some(&reports) } else { None }, scale)
                };
                Ok(underpaint_core::image::encode_png(&pm))
            });
            match res {
                Ok(png) => send(&mut s, 200, "image/png", &png, false),
                Err(e) => send_json(&mut s, 422, &json!({"error": e})),
            }
        }
        ("GET", "/api/pages") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            let res = ENGINE.with(|eng| -> Result<Value, String> {
                let (_, l) = load_for(eng, &sh, &rel)?;
                let scenes = doc::scenes(eng, &l, None);
                let pages = doc::pages(&l, &scenes);
                Ok(json!(pages
                    .iter()
                    .map(|p| json!({"name": p.name, "screens": p.screens.iter().map(|&i| json!({"name": scenes[i].name, "w": scenes[i].w, "h": scenes[i].h})).collect::<Vec<_>>()}))
                    .collect::<Vec<_>>()))
            });
            match res {
                Ok(v) => send_json(&mut s, 200, &v),
                Err(e) => send_json(&mut s, 422, &json!({"error": e})),
            }
        }
        ("GET", "/api/check") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            let res = ENGINE.with(|eng| -> Result<Value, String> {
                let (_, l) = load_for(eng, &sh, &rel)?;
                let scenes = doc::scenes(eng, &l, None);
                Ok(json!(scenes.iter().map(|s| eng.check_loaded(&l, s, None).to_json()).collect::<Vec<_>>()))
            });
            match res {
                Ok(v) => send_json(&mut s, 200, &json!({"ok": true, "screens": v})),
                Err(e) => send_json(&mut s, 200, &json!({"ok": false, "parse_errors": e})),
            }
        }
        ("POST", "/api/export") => {
            let rel = req.q.get("path").cloned().unwrap_or_default();
            let target = req.q.get("target").cloned().unwrap_or_else(|| "html".into());
            let res = ENGINE.with(|eng| -> Result<Vec<String>, String> {
                let (_, l) = load_for(eng, &sh, &rel)?;
                let scenes = doc::scenes(eng, &l, None);
                let want = req.q.get("node").or_else(|| req.q.get("screen")).cloned();
                let want = match want.as_deref().and_then(|v| v.parse::<u32>().ok()) {
                    Some(id) => Some(l.doc.path_of(id).and_then(|p| p.split('/').next().map(|x| x.to_string())).ok_or_else(|| format!("no node with id {}", id))?),
                    None => want,
                };
                let list = doc::pick_screens(&scenes, want.as_deref())?;
                let files = crate::export::export(eng, &l, &list, &target, &sh.root.join("export"))?;
                Ok(files.iter().map(|f| f.strip_prefix(&sh.root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default()).collect())
            });
            match res {
                Ok(f) => send_json(&mut s, 200, &json!({"ok": true, "files": f})),
                Err(e) => send_json(&mut s, 422, &json!({"ok": false, "error": e})),
            }
        }
        ("GET", _) if !path.starts_with("/api/") => {
            if path == "/" || path == "/index.html" {
                match embed::editor_file("index.html") {
                    Some(b) => send(&mut s, 200, "text/html; charset=utf-8", b, true),
                    None => send(&mut s, 200, "text/html; charset=utf-8", PLACEHOLDER.as_bytes(), true),
                }
            } else {
                match embed::editor_file(path) {
                    Some(b) => send(&mut s, 200, embed::mime(path), b, true),
                    None => send_json(&mut s, 404, &json!({"error": "not found"})),
                }
            }
        }
        _ => send_json(&mut s, 405, &json!({"error": format!("{} {} is not supported", req.method, path)})),
    }
}

pub struct Running {
    pub port: u16,
}

pub fn start(root: PathBuf, port: u16, idle_exit: Option<Duration>) -> Result<Running, String> {
    let listener = TcpListener::bind(("127.0.0.1", port)).or_else(|e| if port != 0 { Err(e) } else { TcpListener::bind(("127.0.0.1", 0)) }).map_err(|e| format!("127.0.0.1:{}: {}", port, e))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let mut known = HashMap::new();
    for (p, mt, len) in list_files(&root) {
        known.insert(p, (mt, len));
    }
    let sh = Arc::new(Shared {
        root: root.clone(),
        port,
        clients: Mutex::new(Vec::new()),
        live_clients: AtomicUsize::new(0),
        activity: Mutex::new(Instant::now()),
        ours: Mutex::new(HashMap::new()),
        files: Mutex::new(known),
    });
    let _ = std::fs::create_dir_all(lock_dir());
    let lp = lock_path(&root);
    let lock = json!({"root": root.to_string_lossy(), "port": port, "pid": std::process::id(), "url": url_for(port, None),
        "started": SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)});
    let _ = doc::write_atomic(&lp, lock.to_string().as_bytes());
    {
        let sh = sh.clone();
        std::thread::spawn(move || poller(sh));
    }
    if let Some(idle) = idle_exit {
        let sh = sh.clone();
        let lp = lp.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(5));
            let quiet = sh.activity.lock().map(|a| a.elapsed() > idle).unwrap_or(false);
            if quiet && sh.live_clients.load(Ordering::SeqCst) == 0 {
                remove_lock_if_ours(&lp);
                std::process::exit(0);
            }
        });
    }
    {
        let sh = sh.clone();
        std::thread::spawn(move || {
            for conn in listener.incoming() {
                let Ok(conn) = conn else { continue };
                let sh = sh.clone();
                std::thread::spawn(move || route(conn, sh));
            }
        });
    }
    Ok(Running { port })
}

pub fn remove_lock_if_ours(lp: &Path) {
    if let Ok(t) = std::fs::read_to_string(lp) {
        if let Ok(v) = serde_json::from_str::<Value>(&t) {
            if v["pid"].as_u64() == Some(std::process::id() as u64) {
                let _ = std::fs::remove_file(lp);
            }
        }
    }
}

fn open_browser(url: &str) -> Result<(), String> {
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    cmd.spawn().map(|_| ()).map_err(|e| format!("could not open a browser: {}", e))
}

fn wait_forever() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

pub fn cmd_open(a: &Args) {
    let target = a.pos.get(1).cloned().unwrap_or_else(|| ".".into());
    let (root, file) = canonical_dir(Path::new(&target)).unwrap_or_else(|e| crate::die(&e, 2));
    let quiet = a.has("--quiet");
    let serve_only = a.has("--serve");
    let port: u16 = a.get(&["--port"]).map(|p| p.parse().unwrap_or_else(|_| crate::die("--port needs a number", 2))).unwrap_or(0);
    let idle = a.get(&["--idle-exit"]).and_then(|m| m.parse::<u64>().ok()).map(|m| Duration::from_secs(m * 60));
    let existing = if port == 0 { find_running(&root) } else { None };
    let (url, running) = match existing {
        Some(p) => (url_for(p, file.as_deref()), None),
        None => {
            let r = start(root.clone(), port, if serve_only { idle } else { None }).unwrap_or_else(|e| crate::die(&e, 2));
            (url_for(r.port, file.as_deref()), Some(r))
        }
    };
    if !quiet {
        println!("{}", url);
        if running.is_none() {
            println!("(an Underpaint server was already running for {})", root.display());
        }
    }
    if serve_only {
        if running.is_some() {
            wait_forever();
        }
        return;
    }
    let browser = a.has("--browser") || !cfg!(all(feature = "window", any(target_os = "macos", target_os = "windows", underpaint_gtk)));
    if !browser {
        #[cfg(all(feature = "window", any(target_os = "macos", target_os = "windows", underpaint_gtk)))]
        {
            let title = match &file {
                Some(f) => format!("{} - Underpaint", f),
                None => format!("{} - Underpaint", root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
            };
            let lp = lock_path(&root);
            let owned = running.is_some();
            let res = crate::window::run(
                &url,
                &title,
                Box::new(move || {
                    if owned {
                        remove_lock_if_ours(&lp);
                    }
                }),
            );
            if let Err(e) = res {
                crate::die(&e, 2);
            }
            return;
        }
    }
    open_browser(&url).unwrap_or_else(|e| eprintln!("underpaint: {}; open {} yourself", e, url));
    if running.is_some() {
        if !quiet {
            println!("serving {} (Ctrl+C to stop)", root.display());
        }
        wait_forever();
    }
}

const PLACEHOLDER: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Underpaint</title>
<style>
:root{--bg:#E9E9EC;--panel:#FBFBFC;--ink:#16161A;--muted:#6B6B73;--line:#E2E2E6;--accent:#5B5BD6;--danger:#E5484D}
*{box-sizing:border-box}html,body{margin:0;height:100%}
body{font:13px/1.45 Inter,ui-sans-serif,system-ui,-apple-system,"Segoe UI",sans-serif;color:var(--ink);background:var(--bg);display:grid;grid-template-columns:248px 1fr;grid-template-rows:48px 1fr;-webkit-font-smoothing:antialiased}
header{grid-column:1/3;display:flex;align-items:center;gap:12px;padding:0 16px;background:var(--panel);border-bottom:1px solid var(--line)}
.mark{width:20px;height:20px;border-radius:6px;background:conic-gradient(from 200deg,#5B5BD6,#8E4EC6,#E5484D,#F5A524,#5B5BD6)}
header b{font-weight:600;letter-spacing:-.1px}header .file{color:var(--muted)}
header .status{margin-left:auto;display:flex;align-items:center;gap:8px;color:var(--muted)}
.dot{width:8px;height:8px;border-radius:50%;background:#30A46C;box-shadow:0 0 0 3px #30A46C22}.dot.off{background:#C2C2C8;box-shadow:none}
aside{background:var(--panel);border-right:1px solid var(--line);overflow:auto;padding:12px 8px}
aside h2{font-size:11px;font-weight:600;letter-spacing:.4px;text-transform:uppercase;color:var(--muted);margin:4px 8px 8px}
aside a{display:flex;align-items:center;justify-content:space-between;gap:8px;padding:7px 8px;border-radius:7px;color:inherit;text-decoration:none}
aside a:hover{background:#F0F0F3}aside a.on{background:#EDEDFB;color:#3E3EB0;font-weight:500}
.badge{font-size:11px;padding:1px 6px;border-radius:999px;background:#FDECEC;color:var(--danger);font-weight:600}.badge.ok{background:#E9F6EE;color:#1F7A47}
main{overflow:auto;position:relative}
#pages{display:flex;gap:4px;margin-left:16px}#pages button{font:inherit;font-size:12px;border:0;background:transparent;color:#6B6B73;padding:4px 10px;border-radius:6px;cursor:pointer}#pages button.on{background:#EDEDF7;color:#1F1F2E;font-weight:600}#board{display:block;margin:0 auto;max-width:100%;height:auto;cursor:zoom-in}#board.full{max-width:none;cursor:zoom-out}
.empty{position:absolute;inset:0;display:grid;place-items:center;color:var(--muted);text-align:center;padding:24px}
.empty code{background:#fff;border:1px solid var(--line);border-radius:6px;padding:2px 6px}
pre.err{margin:24px;padding:16px;background:#fff;border:1px solid #F3C4C6;border-radius:10px;color:#A3262B;white-space:pre-wrap;font:12px/1.5 ui-monospace,"JetBrains Mono",Menlo,monospace}
.note{position:fixed;right:16px;bottom:16px;background:var(--ink);color:#fff;padding:8px 12px;border-radius:8px;font-size:12px;opacity:0;transition:opacity .2s}
.note.show{opacity:.92}
</style>
</head>
<body>
<header><div class="mark"></div><b>Underpaint</b><span class="file" id="fname"></span><nav id="pages"></nav><span class="status"><span class="dot off" id="dot"></span><span id="st">connecting</span></span></header>
<aside><h2>Files</h2><nav id="files"></nav></aside>
<main id="main"><div class="empty" id="empty">No <code>.up</code> files in this folder yet.<br>Ask your agent to write one; it appears here as it is written.</div><img id="board" alt=""></main>
<div class="note" id="note"></div>
<script>
const qs=new URLSearchParams(location.search);let cur=qs.get('file');let files=[];let ver=0;
const $=id=>document.getElementById(id);
function note(t){const n=$('note');n.textContent=t;n.classList.add('show');clearTimeout(note.t);note.t=setTimeout(()=>n.classList.remove('show'),1600)}
async function counts(p){try{const r=await fetch('/api/check?path='+encodeURIComponent(p));const j=await r.json();if(!j.ok)return -1;return j.screens.reduce((a,s)=>a+s.errors,0)}catch(e){return 0}}
async function side(){const nav=$('files');nav.innerHTML='';for(const f of files){const a=document.createElement('a');a.href='?file='+encodeURIComponent(f.path);a.textContent=f.path;if(f.path===cur)a.className='on';a.onclick=e=>{e.preventDefault();pick(f.path)};const b=document.createElement('span');b.className='badge';a.appendChild(b);nav.appendChild(a);counts(f.path).then(n=>{if(n===0){b.className='badge ok';b.textContent='ok'}else if(n<0){b.textContent='syntax'}else{b.textContent=n}})}}
function pick(p){cur=p;history.replaceState(null,'','?file='+encodeURIComponent(p));side();draw()}
let page='';let pagesOf='';async function tabs(){const nav=$('pages');nav.innerHTML='';if(!cur)return;const r=await fetch('/api/pages?path='+encodeURIComponent(cur));if(!r.ok)return;const ps=await r.json();if(pagesOf!==cur){page='';pagesOf=cur}if(!ps.some(p=>p.name===page))page=ps.length?ps[0].name:'';if(ps.length<2)return;for(const p of ps){const b=document.createElement('button');b.textContent=p.name;if(p.name===page)b.className='on';b.onclick=()=>{page=p.name;draw()};nav.appendChild(b)}}async function draw(){$('fname').textContent=cur||'';$('empty').style.display=files.length?'none':'grid';if(!cur)return;await tabs();const m=$('main');const old=m.querySelector('pre.err');if(old)old.remove();const r=await fetch('/api/render?board=1&scale='+(devicePixelRatio>1?1.5:1)+'&page='+encodeURIComponent(page)+'&path='+encodeURIComponent(cur)+'&v='+(++ver));const img=$('board');if(r.ok){const b=await r.blob();const u=URL.createObjectURL(b);img.onload=()=>{img.style.width=(img.naturalWidth/(devicePixelRatio>1?1.5:1))+'px';URL.revokeObjectURL(u)};img.onclick=()=>img.classList.toggle('full');img.src=u;img.style.display='block'}else{const j=await r.json();img.style.display='none';const pre=document.createElement('pre');pre.className='err';pre.textContent=j.error||'cannot draw';m.appendChild(pre)}}
function connect(){const es=new EventSource('/api/events');es.onopen=()=>{$('dot').className='dot';$('st').textContent='live'};es.onerror=()=>{$('dot').className='dot off';$('st').textContent='reconnecting'};es.onmessage=e=>{const m=JSON.parse(e.data);if(m.type==='hello'||m.type==='files'){files=m.files;if(!cur&&files.length)cur=files[0].path;side();draw()}else if(m.type==='changed'){if(m.path===cur){draw();note((m.by==='agent'?'Agent':'Editor')+' changed '+m.path)}side()}}}
connect();
</script>
</body>
</html>
"##;
