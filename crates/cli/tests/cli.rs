use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_underpaint")).args(args).current_dir(root()).output().expect("run underpaint")
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("underpaint-test-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn report(file: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_underpaint")).arg("check").arg(file).arg("--json").output().unwrap();
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{}: {} {}", file.display(), e, String::from_utf8_lossy(&out.stderr)))
}

#[test]
fn check_reports_the_demo_defects_and_exits_1() {
    let out = run(&["check", "demo/login.up", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    let d = v["defects"].as_array().unwrap();
    assert_eq!(d.len(), 2, "{}", v);
    assert_eq!(d[0]["check"], "contrast");
    assert_eq!(d[0]["path"], "Login/page/form/hint");
    assert_eq!(d[1]["check"], "overflow");
    assert_eq!(d[1]["path"], "Login/page/actions/signin/label");
    assert!((d[1]["px"].as_f64().unwrap() - 14.0).abs() < 0.5);
    let fixed = run(&["check", "demo/login-fixed.up"]);
    assert_eq!(fixed.status.code(), Some(0), "{}", String::from_utf8_lossy(&fixed.stdout));
    assert!(String::from_utf8_lossy(&fixed.stdout).contains("0 defects found"));
}

#[test]
fn windows_line_endings_give_the_same_report() {
    let d = scratch("crlf");
    let file = d.join("login.up");
    let src = std::fs::read_to_string(root().join("demo").join("login.up")).unwrap().replace("\r\n", "\n").replace('\n', "\r\n");
    std::fs::write(&file, src).unwrap();
    let v = report(&file);
    let lines: Vec<i64> = v["defects"].as_array().unwrap().iter().map(|d| d["line"].as_i64().unwrap()).collect();
    assert_eq!(lines, vec![31, 36]);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn render_writes_png_and_svg() {
    let d = scratch("render");
    let png = d.join("login.png");
    let svg = d.join("login.svg");
    assert!(run(&["render", "demo/login.up", "--overlay", "-o", png.to_str().unwrap()]).status.success());
    let bytes = std::fs::read(&png).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    assert_eq!((w, h), (780, 1688));
    assert!(run(&["render", "demo/login.up", "-o", svg.to_str().unwrap()]).status.success());
    let text = std::fs::read_to_string(&svg).unwrap();
    assert!(text.contains("<svg") && text.contains("</svg>"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn patch_fixes_a_copy_of_the_demo() {
    let d = scratch("patch");
    let file = d.join("login.up");
    std::fs::copy(root().join("demo").join("login.up"), &file).unwrap();
    let ops = d.join("ops.json");
    std::fs::write(&ops, r##"[{"op":"set","path":"Login/page/actions/signin","props":{"w":120}},{"op":"token","name":"hint","value":"#64748B"}]"##).unwrap();
    let out = run(&["patch", file.to_str().unwrap(), ops.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(report(&file)["defects"].as_array().unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn diff_lists_fixed_defects() {
    let out = run(&["diff", "demo/login.up", "demo/login-fixed.up", "--json"]);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("fixed"), "{}", text);
}

#[test]
fn guide_layout_and_html() {
    let g = run(&["guide"]);
    assert!(String::from_utf8_lossy(&g.stdout).starts_with("# underpaint screen format"));
    let l = run(&["layout", "demo/login.up"]);
    let v: Value = serde_json::from_slice(&l.stdout).unwrap();
    assert!(v["nodes"].as_array().unwrap().len() > 10);
    let h = run(&["html", "demo/login.up"]);
    assert!(String::from_utf8_lossy(&h.stdout).contains("data-p=\"Login/page/actions/signin\""));
}

fn mcp(cwd: &Path, msgs: &[String]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint")).arg("mcp").current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for m in msgs {
            writeln!(stdin, "{}", m).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect()
}

fn call(id: u32, name: &str, args: Value) -> String {
    serde_json::json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}}).to_string()
}

fn text_of(reply: &Value) -> String {
    reply["result"]["content"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n")
}

fn png_size(b64: &str) -> (u32, u32) {
    let bytes = underpaint_core::image::b64_decode(b64).unwrap();
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    (u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]), u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]))
}

#[test]
fn mcp_legacy_session_writes_renders_and_patches() {
    let d = scratch("mcp-legacy");
    let app = std::fs::read_to_string(root().join("crates/cli/tests/fixtures/app.up")).unwrap();
    let login = std::fs::read_to_string(root().join("demo/login.up")).unwrap();
    let msgs = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        call(3, "write", serde_json::json!({"path": "login.up", "text": login})),
        call(4, "render", serde_json::json!({"path": "login.up", "out": "login.png"})),
        call(5, "patch", serde_json::json!({"path": "login.up", "ops": [{"op":"set","path":"Login/page/actions/signin","props":{"w":120}},{"op":"token","name":"hint","value":"#64748B"}]})),
        call(6, "write", serde_json::json!({"path": "app.up", "text": app})),
        call(7, "render", serde_json::json!({"path": "app.up", "node": "Home/card"})),
        call(8, "write", serde_json::json!({"path": "bad.up", "text": "screen A w=390 h=844\n  row \"open\n  rect r w=10 h=\n"})),
        call(9, "nope", serde_json::json!({})),
        call(10, "read", serde_json::json!({"path": "login.up"})),
    ];
    let r = mcp(&d, &msgs);
    assert_eq!(r.len(), 10, "{:?}", r);
    assert_eq!(r[0]["result"]["protocolVersion"], "2025-06-18");
    assert!(r[0]["result"]["instructions"].as_str().unwrap().contains("guide"));
    let tools: Vec<&str> = r[1]["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for t in ["guide", "write", "read", "patch", "render", "check", "defect", "export", "canvas", "icons"] {
        assert!(tools.contains(&t), "{:?}", tools);
    }
    let w = &r[2]["result"];
    assert_eq!(w["isError"], false);
    assert!(text_of(&r[2]).contains("2 errors"), "{}", text_of(&r[2]));
    assert_eq!(w["content"][1]["type"], "image");
    let (iw, ih) = png_size(w["content"][1]["data"].as_str().unwrap());
    assert!(ih <= 1568 && iw * ih <= 1_150_000 + 1568, "{}x{}", iw, ih);
    let clean = std::fs::read(d.join("login.png")).unwrap();
    let pm = underpaint_core::tiny_skia::Pixmap::decode_png(&clean).unwrap();
    assert_eq!((pm.width(), pm.height()), (780, 1688));
    let reds = pm.pixels().iter().filter(|p| p.red() > 200 && p.green() < 60 && p.blue() < 60).count();
    assert_eq!(reds, 0, "the file written with out must have no defect boxes");
    assert!(text_of(&r[4]).contains("0 errors"), "{}", text_of(&r[4]));
    assert!(text_of(&r[4]).contains("fixed"), "{}", text_of(&r[4]));
    assert!(text_of(&r[5]).contains("3 screens"), "{}", text_of(&r[5]));
    assert!(text_of(&r[5]).contains("board of 3 screens"), "{}", text_of(&r[5]));
    let (bw, bh) = png_size(r[5]["result"]["content"][1]["data"].as_str().unwrap());
    assert!(bw > bh && bw <= 1568, "{}x{}", bw, bh);
    assert!(text_of(&r[6]).contains("Home/card"), "{}", text_of(&r[6]));
    assert_eq!(r[7]["result"]["isError"], true);
    let bad = text_of(&r[7]);
    assert!(bad.contains(":2:") && bad.contains(":3:"), "all parse errors in one reply: {}", bad);
    assert_eq!(r[8]["error"]["code"], -32602);
    assert!(text_of(&r[9]).contains("   1  "), "{}", text_of(&r[9]));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn mcp_modern_requests_carry_their_version() {
    let d = scratch("mcp-modern");
    let meta = serde_json::json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}});
    let msgs = [
        serde_json::json!({"jsonrpc":"2.0","id":"d1","method":"server/discover","params":{"_meta": meta}}).to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{"_meta": meta}}).to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"guide","arguments":{},"_meta": meta}}).to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/list","params":{"_meta": {"io.modelcontextprotocol/protocolVersion": "1900-01-01", "io.modelcontextprotocol/clientCapabilities": {}}}}).to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":5,"method":"tools/list","params":{"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}}).to_string(),
    ];
    let r = mcp(&d, &msgs);
    assert_eq!(r.len(), 5);
    assert_eq!(r[0]["result"]["resultType"], "complete");
    assert!(r[0]["result"]["supportedVersions"].as_array().unwrap().contains(&serde_json::json!("2026-07-28")));
    assert_eq!(r[0]["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "underpaint");
    assert_eq!(r[1]["result"]["resultType"], "complete");
    assert!(r[1]["result"]["tools"].as_array().unwrap().len() >= 10);
    assert!(text_of(&r[2]).contains("underpaint"));
    assert_eq!(r[3]["error"]["code"], -32022);
    assert_eq!(r[3]["error"]["data"]["requested"], "1900-01-01");
    assert_eq!(r[4]["error"]["code"], -32602);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn render_page_draws_a_board() {
    let d = scratch("board");
    let out = d.join("board.png");
    let o = run(&["render", "crates/cli/tests/fixtures/app.up", "--page", "--scale", "1", "-o", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stdout).contains("3 screens"));
    let pm = underpaint_core::tiny_skia::Pixmap::decode_png(&std::fs::read(&out).unwrap()).unwrap();
    assert_eq!(pm.width(), 72 * 2 + 393 * 3 + 80 * 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn parse_errors_are_all_reported_with_their_source_line() {
    let d = scratch("parse");
    let f = d.join("bad.up");
    std::fs::write(&f, "screen A w=390 h=844\n  col\n    row \"open\n    text ok \"fine\"\n    rect r w=10 h=\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["check", f.to_str().unwrap()]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("bad.up:3:") && e.contains("bad.up:5:"), "{}", e);
    assert!(e.contains("|     rect r w=10 h="), "{}", e);
    let j = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["check", f.to_str().unwrap(), "--json"]).output().unwrap();
    let v: Value = serde_json::from_slice(&j.stdout).unwrap();
    assert_eq!(v["parse_errors"].as_array().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn width_relays_out_the_screen() {
    let l = run(&["layout", "demo/login.up", "--width", "320"]);
    let v: Value = serde_json::from_slice(&l.stdout).unwrap();
    assert_eq!(v["w"], 320.0);
}

#[test]
fn export_html_writes_a_folder_per_screen() {
    let d = scratch("export");
    let o = run(&["export", "crates/cli/tests/fixtures/app.up", "--to", "html", "-o", d.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    for s in ["Welcome", "Home", "Settings"] {
        let html = std::fs::read_to_string(d.join(s).join("index.html")).unwrap();
        assert!(html.contains("<html") || html.contains("<!doctype") || html.contains("<!DOCTYPE"));
        assert!(d.join(s).join("InterVariable.ttf").exists());
    }
    let bad = run(&["export", "demo/login.up", "--to", "pdf"]);
    assert_eq!(bad.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&d);
}

fn http(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    use std::io::Read;
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(s, "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", method, path, port, body.len()).unwrap();
    s.write_all(body).unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let code = String::from_utf8_lossy(&buf[..split]).split_whitespace().nth(1).unwrap().parse().unwrap();
    (code, buf[split + 4..].to_vec())
}

#[test]
fn live_server_serves_files_events_and_renders() {
    use std::io::{BufRead, BufReader, Read};
    let d = scratch("server");
    std::fs::copy(root().join("crates/cli/tests/fixtures/app.up"), d.join("app.up")).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["open", d.to_str().unwrap(), "--serve", "--port", "0"]).stdout(Stdio::piped()).spawn().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut url = String::new();
    out.read_line(&mut url).unwrap();
    let port: u16 = url.trim().trim_start_matches("http://127.0.0.1:").trim_end_matches('/').parse().unwrap();
    let (c, b) = http(port, "GET", "/api/info", b"");
    assert_eq!(c, 200);
    let info: Value = serde_json::from_slice(&b).unwrap();
    assert_eq!(info["app"], "underpaint");
    let (c, b) = http(port, "GET", "/api/files", b"");
    assert_eq!(c, 200);
    assert!(String::from_utf8_lossy(&b).contains("app.up"));
    let (c, b) = http(port, "GET", "/api/file?path=app.up", b"");
    assert_eq!(c, 200);
    assert!(String::from_utf8_lossy(&b).starts_with("tokens"));
    assert_eq!(http(port, "GET", "/api/file?path=../etc/passwd", b"").0, 404);
    assert_eq!(http(port, "PUT", "/api/file?path=x.sh", b"echo").0, 400);
    let (c, b) = http(port, "GET", "/api/render?path=app.up&screen=Home", b"");
    assert_eq!(c, 200);
    assert_eq!(&b[..8], b"\x89PNG\r\n\x1a\n");
    let (c, b) = http(port, "GET", "/", b"");
    assert_eq!(c, 200);
    assert!(String::from_utf8_lossy(&b).contains("<html"));
    let (c, _) = http(port, "GET", "/api/asset?src=font:Inter", b"");
    assert_eq!(c, 200);
    let png: &[u8] = b"\x89PNG\r\n\x1a\nnot-a-real-image";
    assert_eq!(http(port, "PUT", "/api/asset?path=images/pic.png", png).0, 200);
    assert_eq!(std::fs::read(d.join("images/pic.png")).unwrap(), png);
    assert_eq!(http(port, "GET", "/api/asset?src=images/pic.png", b"").0, 200);
    assert_eq!(http(port, "PUT", "/api/asset?path=run.sh", b"echo").0, 400);
    assert_eq!(http(port, "PUT", "/api/asset?path=../out.png", png).0, 400);

    let mut ev = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    ev.set_read_timeout(Some(std::time::Duration::from_secs(10))).unwrap();
    write!(ev, "GET /api/events HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n", port).unwrap();
    let mut evr = BufReader::new(ev.try_clone().unwrap());
    let mut events = Vec::new();
    let mut line = String::new();
    while evr.read_line(&mut line).unwrap() > 0 {
        if let Some(data) = line.trim().strip_prefix("data: ") {
            events.push(serde_json::from_str::<Value>(data).unwrap());
            if events.len() == 1 {
                break;
            }
        }
        line.clear();
    }
    assert_eq!(events[0]["type"], "hello");
    let src = std::fs::read_to_string(d.join("app.up")).unwrap().replace("Good morning, Ana", "Good evening, Ana");
    let (c, _) = http(port, "PUT", "/api/file?path=app.up", src.as_bytes());
    assert_eq!(c, 200);
    std::thread::sleep(std::time::Duration::from_millis(400));
    let agent = src.replace("Good evening", "Hello");
    std::fs::write(d.join("app.up"), &agent).unwrap();
    let mut by = Vec::new();
    line.clear();
    while by.len() < 2 && evr.read_line(&mut line).unwrap() > 0 {
        if let Some(data) = line.trim().strip_prefix("data: ") {
            let v: Value = serde_json::from_str(data).unwrap();
            if v["type"] == "changed" {
                by.push((v["by"].as_str().unwrap().to_string(), v["text"].as_str().unwrap().contains("Hello")));
            }
        }
        line.clear();
    }
    assert_eq!(by, vec![("editor".to_string(), false), ("agent".to_string(), true)]);
    let (c, b) = http(port, "POST", "/api/export?path=app.up&screen=Home&target=html", b"");
    assert_eq!(c, 200, "{}", String::from_utf8_lossy(&b));
    assert!(d.join("export").join("Home").join("index.html").exists());
    child.kill().unwrap();
    let _ = child.wait();
    let mut rest = Vec::new();
    let _ = out.read_to_end(&mut rest);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn guide_topics_and_fmt_write() {
    let g = run(&["guide", "reference"]);
    assert!(String::from_utf8_lossy(&g.stdout).contains("format, version 2"));
    let bad = run(&["guide", "no-such-topic"]);
    assert_eq!(bad.status.code(), Some(2));
    let d = scratch("fmt");
    let f = d.join("a.up");
    std::fs::write(&f, "screen A   w=390 h=844\n  text t \"Hi\"   size=16\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["fmt", f.to_str().unwrap(), "--write"]).output().unwrap();
    assert!(o.status.success());
    assert_eq!(std::fs::read_to_string(&f).unwrap(), "screen A w=390 h=844\n  text t \"Hi\" size=16\n");
    let _ = std::fs::remove_dir_all(&d);
}

fn names_node(path: &str, want: &str) -> bool {
    let segs: Vec<&str> = path.split('/').collect();
    let mut k = 0;
    for w in want.split('/') {
        while k < segs.len() && segs[k] != w {
            k += 1;
        }
        if k == segs.len() {
            return false;
        }
        k += 1;
    }
    true
}

fn matches(d: &Value, check: &str, want: &str) -> bool {
    let dc = d["check"].as_str().unwrap();
    let same = dc == check || (check == "outside" && dc == "overflow" && d["message"].as_str().unwrap().contains("past the"));
    if !same {
        return false;
    }
    let mut paths = vec![d["path"].as_str().unwrap()];
    if dc == "overlap" || dc == "spacing" {
        if let Some(o) = d["other"].as_str() {
            paths.push(o);
        }
    }
    paths.iter().any(|p| names_node(p, want))
}

fn evaluate(folder: &str) -> (usize, usize, Vec<String>, Vec<String>) {
    let dir = root().join(folder);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().map(|x| x == "up").unwrap_or(false)).collect();
    files.sort();
    let (mut planted, mut caught) = (0, 0);
    let mut missed = Vec::new();
    let mut extra_errors = Vec::new();
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        let exp: Vec<(String, String)> = src
            .lines()
            .filter_map(|l| l.trim().strip_prefix("// expect:"))
            .map(|r| {
                let mut it = r.split_whitespace();
                (it.next().unwrap().to_string(), it.next().unwrap().trim_matches('/').to_string())
            })
            .collect();
        let v = report(f);
        let defects = v["defects"].as_array().unwrap();
        let mut used = vec![false; defects.len()];
        let mut merged = vec![false; defects.len()];
        for (check, want) in &exp {
            planted += 1;
            let hit = (0..defects.len()).find(|&i| {
                let reuse = check == "outside" && defects[i]["check"] == "overflow" && !merged[i];
                (!used[i] || reuse) && matches(&defects[i], check, want)
            });
            match hit {
                Some(i) => {
                    if used[i] {
                        merged[i] = true;
                    }
                    used[i] = true;
                    caught += 1;
                }
                None => missed.push(format!("{}: {} {}", f.display(), check, want)),
            }
        }
        for (i, d) in defects.iter().enumerate() {
            if !used[i] && d["severity"] == "error" {
                extra_errors.push(format!("{}: {} {} {}", f.display(), d["check"], d["path"], d["message"]));
            }
        }
    }
    (planted, caught, missed, extra_errors)
}

#[test]
fn evaluation_screens_catch_every_planted_defect() {
    for (folder, at_least) in [("tests/corpus-tuning", 100), ("tests/corpus-holdout", 50), ("tests/corpus-real", 14), ("tests/corpus-clean", 0)] {
        let (planted, caught, missed, extra) = evaluate(folder);
        assert!(planted >= at_least, "{}: only {} expectations found", folder, planted);
        assert!(missed.is_empty(), "{}: missed {:?}", folder, missed);
        assert!(extra.is_empty(), "{}: unplanted errors {:?}", folder, extra);
        assert_eq!(planted, caught);
    }
}

#[test]
fn figma_import_maps_layout_components_and_paint() {
    let dir = scratch("figma");
    let src = root().join("tests/figma/handmade-welcome.json");
    let out = dir.join("welcome.up");
    let o = run(&["import", "figma", src.to_str().unwrap(), "-o", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert!(stdout.contains("1 pages, 2 frames, 1 components"), "{}", stdout);
    let up = std::fs::read_to_string(&out).unwrap();
    for want in [
        "component Button variant=Primary|Secondary labelText=\"Continue\"",
        "  when variant=Secondary\n    root.fill=#F0F0F5 Label.color=#121217",
        "page \"Mobile\" bg=#E9E9EC",
        "screen Welcome w=393 h=852 x=0 y=0 fill=#FAFAF7",
        "fill=\"linear(",
        "ellipse Sun x=224 y=24 ch=right w=120 h=120",
        "path Ridge x=0 y=160 ch=lr cv=bottom w=345 h=120 d=\"M0 120L0 70",
        "text Title \"Plan trips with friends,\" w=fill style=heading.h1 color=$color.ink",
        "span \" not spreadsheets\" weight=800 color=#5B5BD6",
        "image Avatar \"images/a1b2c3.png\" w=48 h=48 radius=full alt=\"\"",
        "Button Button variant=Secondary labelText=\"Skip for now\" w=fill",
        "Button Button-2 labelText=\"Create account\" w=fill",
        "rect Tilted x=140 y=40 w=80 h=40 fill=#5B5BD6 radius=8 rotate=15",
        "heading.h1 size=28 weight=700 lh=36 tracking=-0.4",
        "color.ink #121217",
    ] {
        assert!(up.contains(want), "missing {:?} in\n{}", want, up);
    }
}

#[test]
fn pages_pick_their_own_screens_and_patch_uses_core_ops() {
    let dir = scratch("pages");
    let f = dir.join("two.up");
    std::fs::write(
        &f,
        "page \"Mobile\"\n  screen A w=200 h=100 fill=#FFFFFF\n    text title \"One\" size=14\n\npage \"Desktop\"\n  screen B w=400 h=100 fill=#FFFFFF\n    text title \"Two\" size=14\n  screen C w=300 h=100 fill=#FFFFFF\n    text title \"Three\" size=14\n",
    )
    .unwrap();
    let out = dir.join("desk.png");
    let o = run(&["render", f.to_str().unwrap(), "--page", "Desktop", "--scale", "1", "-o", out.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let png = std::fs::read(&out).unwrap();
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    assert_eq!(w, 72 * 2 + 400 + 300 + 80);
    let ops = dir.join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op":"set","path":"B/title","props":{"size":20,"weight":600}},{"op":"rename","path":"C/title","name":"heading"},{"op":"replace","find":"\"One\"","with":"\"Uno\""}]"#,
    )
    .unwrap();
    let o = run(&["patch", f.to_str().unwrap(), ops.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("text title \"Two\" size=20 weight=600"), "{}", text);
    assert!(text.contains("text heading \"Three\""), "{}", text);
    assert!(text.contains("\"Uno\""), "{}", text);
    assert!(text.contains("page \"Desktop\""), "{}", text);
    std::fs::write(&ops, r#"[{"op":"replace","find":"text heading","with":"Card 1 heading"}]"#).unwrap();
    let o = run(&["patch", f.to_str().unwrap(), ops.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("nothing was changed"), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read_to_string(&f).unwrap(), text);
    let fmt = run(&["fmt", f.to_str().unwrap()]);
    assert_eq!(String::from_utf8_lossy(&fmt.stdout), text, "patch output is canonical");
}

#[test]
fn a_patch_with_several_bad_edits_names_every_one_and_changes_nothing() {
    let dir = scratch("patch-all-errors");
    let f = dir.join("one.up");
    std::fs::write(&f, "screen A w=200 h=100 fill=#FFFFFF\n  text title \"One\" size=14\n  text sub \"Two\" size=12\n").unwrap();
    let before = std::fs::read_to_string(&f).unwrap();
    let ops = dir.join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op":"set","path":"A/title","props":{"size":20}},{"op":"replace","find":"\"Three\"","with":"\"3\""},{"op":"set","path":"A/sub","props":{"weight":600}},{"op":"set","path":"A/missing","props":{"size":9}},{"op":"replace","find":"size=14","with":"size=16"}]"#,
    )
    .unwrap();
    let o = run(&["patch", f.to_str().unwrap(), ops.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(err.contains("3 of 5 edits failed"), "{}", err);
    assert!(err.contains("op 2 (replace)"), "{}", err);
    assert!(err.contains("op 4 (set)"), "{}", err);
    assert!(err.contains("op 5 (replace)"), "{}", err);
    assert!(!err.contains("op 1 ") && !err.contains("op 3 "), "{}", err);
    assert_eq!(std::fs::read_to_string(&f).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn replace_finds_a_block_written_at_another_indentation() {
    let dir = scratch("patch-indent");
    let f = dir.join("one.up");
    std::fs::write(&f, "screen A w=200 h=300 fill=#FFFFFF\n  col list gap=8\n    row r1 gap=4\n      text a \"One\" size=14\n      text b \"Two\" size=12\n    row r2 gap=4\n      text c \"Three\" size=14\n").unwrap();
    let ops = dir.join("ops.json");
    std::fs::write(
        &ops,
        r#"[{"op":"replace","find":"  row r1 gap=4\n    text a \"One\" size=14\n    text b \"Two\" size=12\n","with":"  row r1 gap=6\n    text a \"Uno\" size=14\n"},{"op":"replace","find":"size=14\n        text x","with":"size=15\n        text y"},{"op":"replace","find":"gap=4\n  text c \"Three\"","with":"gap=2\n  text c \"Tres\""}]"#,
    )
    .unwrap();
    let o = run(&["patch", f.to_str().unwrap(), ops.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(err.contains("op 2 (replace)") && !err.contains("op 1 ") && !err.contains("op 3 "), "{}", err);
    std::fs::write(
        &ops,
        r#"[{"op":"replace","find":"  row r1 gap=4\n    text a \"One\" size=14\n    text b \"Two\" size=12\n","with":"  row r1 gap=6\n    text a \"Uno\" size=14\n"},{"op":"replace","find":"gap=4\n  text c \"Three\"","with":"gap=2\n  text c \"Tres\""}]"#,
    )
    .unwrap();
    let o = run(&["patch", f.to_str().unwrap(), ops.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("    row r1 gap=6\n      text a \"Uno\" size=14\n    row r2 gap=2\n      text c \"Tres\" size=14"), "{}", text);
    assert!(!text.contains("\"Two\""), "{}", text);
    let _ = std::fs::remove_dir_all(&dir);
}
