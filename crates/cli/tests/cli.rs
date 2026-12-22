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
    assert!(String::from_utf8_lossy(&fixed.stdout).contains("all checks pass"));
}

#[test]
fn windows_line_endings_give_the_same_report() {
    let d = scratch("crlf");
    let file = d.join("login.up");
    let src = std::fs::read_to_string(root().join("demo").join("login.up")).unwrap().replace("\r\n", "\n").replace('\n', "\r\n");
    std::fs::write(&file, src).unwrap();
    let v = report(&file);
    let lines: Vec<i64> = v["defects"].as_array().unwrap().iter().map(|d| d["line"].as_i64().unwrap()).collect();
    assert_eq!(lines, vec![30, 35]);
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

#[test]
fn mcp_session_over_stdio() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint"))
        .arg("mcp")
        .current_dir(root())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let file = root().join("demo").join("login.up");
    let msgs = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#.to_string(),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#.to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"check","arguments":{"file": file.to_str().unwrap()}}}).to_string(),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"render","arguments":{"file": file.to_str().unwrap()}}}).to_string(),
    ];
    {
        let mut stdin = child.stdin.take().unwrap();
        for m in &msgs {
            writeln!(stdin, "{}", m).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    let replies: Vec<Value> = String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty()).map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 4);
    assert_eq!(replies[0]["id"], 1);
    let tools: Vec<&str> = replies[1]["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for t in ["guide", "render", "check", "defect", "patch", "diff"] {
        assert!(tools.contains(&t), "{:?}", tools);
    }
    let check_text = replies[2]["result"]["content"][0]["text"].as_str().unwrap();
    let v: Value = serde_json::from_str(check_text).unwrap();
    assert_eq!(v["errors"], 2);
    assert_eq!(replies[3]["result"]["content"][0]["type"], "image");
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
    for folder in ["tests/corpus-tuning", "tests/corpus-holdout"] {
        let (planted, caught, missed, extra) = evaluate(folder);
        assert!(planted >= 50, "{}: only {} expectations found", folder, planted);
        assert!(missed.is_empty(), "{}: missed {:?}", folder, missed);
        assert!(extra.is_empty(), "{}: unplanted errors {:?}", folder, extra);
        assert_eq!(planted, caught);
    }
}
