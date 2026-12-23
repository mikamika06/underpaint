use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const DOC: &str = "tokens\n  accent #2457D6\nscreen Home w=393 h=852 fill=#FFFFFF\n  col page w=fill h=fill p=24 gap=12\n    text title \"Welcome\" size=28 color=#0B0B0F\n    text sub \"Sign in to continue\" size=15 color=#3F3F46\n    rect chip w=80 h=44 radius=8 fill=$accent\n    col footer gap=8\n      text note \"Terms apply\" size=13 color=#3F3F46\n";

const EDITED: &str = "tokens\n  accent #C01F33\nscreen Home w=393 h=852 fill=#FFFFFF\n  col page w=fill h=fill p=24 gap=12\n    text sub \"Sign in to continue\" size=15 color=#3F3F46\n    text title \"Good morning\" size=32 color=#0B0B0F\n    col footer gap=8\n      text note \"Terms apply\" size=13 color=#3F3F46\n      rect chip w=80 h=44 radius=8 fill=$accent\n    text extra \"Added by hand\" size=13 color=#3F3F46\n";

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("underpaint-seen-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn session(cwd: &Path, calls: &[(&str, Value)]) -> Vec<(bool, String)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint")).arg("mcp").current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for (i, (name, args)) in calls.iter().enumerate() {
            writeln!(stdin, "{}", json!({"jsonrpc":"2.0","id":i + 1,"method":"tools/call","params":{"name":name,"arguments":args}})).unwrap();
        }
    }
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            let text = v["result"]["content"].as_array().unwrap().iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
            (v["result"]["isError"].as_bool().unwrap(), text)
        })
        .collect()
}

fn one(cwd: &Path, name: &str, args: Value) -> (bool, String) {
    session(cwd, &[(name, args)]).remove(0)
}

fn disk(d: &Path) -> String {
    std::fs::read_to_string(d.join("app.up")).unwrap()
}

#[test]
fn write_refuses_to_erase_outside_edits_until_read_or_forced() {
    let d = scratch("write");
    let first = one(&d, "write", json!({"path": "app.up", "text": DOC, "render": false}));
    assert!(!first.0, "{}", first.1);
    assert!(d.join(".underpaint/seen/app.up").exists());
    assert_eq!(std::fs::read_to_string(d.join(".underpaint/.gitignore")).unwrap(), "*\n");
    std::fs::write(d.join("app.up"), EDITED).unwrap();

    let refused = one(&d, "write", json!({"path": "app.up", "text": DOC}));
    assert!(refused.0, "{}", refused.1);
    for want in [
        "was not written",
        "token accent: #2457D6 -> #C01F33",
        "Home/page/title: text \"Welcome\" -> \"Good morning\"",
        "Home/page/title: size 28 -> 32",
        "reordered",
        "Home/page/footer/chip: moved here from Home/page/chip",
        "Home/page/extra: added text \"Added by hand\"",
        "force: true",
    ] {
        assert!(refused.1.contains(want), "missing {:?} in {}", want, refused.1);
    }
    assert_eq!(disk(&d), EDITED);
    let again = one(&d, "write", json!({"path": "app.up", "text": DOC}));
    assert!(again.0, "a refusal does not count as seeing the file: {}", again.1);

    let same = one(&d, "write", json!({"path": "app.up", "text": EDITED, "render": false}));
    assert!(!same.0, "writing what is already there erases nothing: {}", same.1);

    std::fs::write(d.join("app.up"), disk(&d).replace("Good morning", "Evening")).unwrap();
    let forced = one(&d, "write", json!({"path": "app.up", "text": DOC, "force": true, "render": false}));
    assert!(!forced.0, "{}", forced.1);
    assert!(disk(&d).contains("\"Welcome\""));

    std::fs::write(d.join("app.up"), EDITED).unwrap();
    let r = session(&d, &[("read", json!({"path": "app.up"})), ("write", json!({"path": "app.up", "text": DOC, "render": false}))]);
    assert!(r[0].1.starts_with("Changed outside since you last saw this file"), "{}", r[0].1);
    assert!(r[0].1.contains("Keep these changes."));
    assert!(!r[1].0, "{}", r[1].1);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_other_tool_says_what_changed_and_patch_keeps_it() {
    let d = scratch("note");
    one(&d, "write", json!({"path": "app.up", "text": DOC, "render": false}));
    let small = DOC.replace("#FFFFFF", "#FEFEFE").replace("\"Terms apply\" size=13 color=#3F3F46", "\"Terms\" size=9 color=#D4D4D8");
    let calls = [
        ("read", json!({"path": "app.up"})),
        ("render", json!({"path": "app.up"})),
        ("check", json!({"path": "app.up"})),
        ("defect", json!({"path": "app.up", "id": "D1"})),
        ("layout", json!({"path": "app.up"})),
        ("export", json!({"path": "app.up", "out": "out"})),
        ("patch", json!({"path": "app.up", "ops": [{"op":"set","path":"Home/page/chip","props":{"w":120}}], "render": false})),
    ];
    for (name, args) in calls {
        one(&d, "read", json!({"path": "app.up"}));
        let before = if disk(&d).contains("\"Terms\"") { DOC.to_string() } else { small.clone() };
        std::fs::write(d.join("app.up"), &before).unwrap();
        let r = one(&d, name, args.clone());
        assert!(!r.0, "{}: {}", name, r.1);
        assert!(r.1.starts_with("Changed outside since you last saw this file (in the editor or by hand):\n  - "), "{}: {}", name, r.1);
        assert!(r.1.contains("Home/page/footer/note: text"), "{}: {}", name, r.1);
        let next = one(&d, "check", json!({"path": "app.up"}));
        assert_eq!(next.1.contains("Changed outside"), name != "read" && name != "patch", "{}: {}", name, next.1);
    }
    std::fs::write(d.join("app.up"), disk(&d).replace("\"Welcome\"", "\"Kept by patch\"")).unwrap();
    let p = one(&d, "patch", json!({"path": "app.up", "ops": [{"op":"set","path":"Home/page/chip","props":{"w":96}}], "render": false}));
    assert!(!p.0 && p.1.contains("\"Welcome\" -> \"Kept by patch\""), "{}", p.1);
    assert!(disk(&d).contains("Kept by patch") && disk(&d).contains("w=96"), "{}", disk(&d));
    let w = one(&d, "write", json!({"path": "app.up", "text": disk(&d).replace("w=96", "w=100"), "render": false}));
    assert!(!w.0, "{}", w.1);

    let drawn = one(&d, "check", json!({"text": DOC}));
    assert!(!drawn.1.contains("Changed outside"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_note_is_not_a_read_so_write_stays_refused_until_the_agent_reads() {
    let d = scratch("noteonly");
    one(&d, "write", json!({"path": "app.up", "text": DOC, "render": false}));
    std::fs::write(d.join("app.up"), EDITED).unwrap();
    let r = session(&d, &[
        ("render", json!({"path": "app.up"})),
        ("write", json!({"path": "app.up", "text": DOC, "render": false})),
        ("check", json!({"path": "app.up"})),
    ]);
    assert!(!r[0].0 && r[0].1.starts_with("Changed outside since you last saw this file"), "{}", r[0].1);
    assert!(r[1].0 && r[1].1.contains("was not written"), "{}", r[1].1);
    assert!(r[2].1.starts_with("Changed outside"), "{}", r[2].1);
    assert_eq!(disk(&d), EDITED);
    let r = session(&d, &[("read", json!({"path": "app.up"})), ("write", json!({"path": "app.up", "text": DOC, "render": false}))]);
    assert!(!r[1].0, "{}", r[1].1);
    assert_eq!(disk(&d), one(&d, "read", json!({"path": "app.up"})).1.lines().skip(1).map(|l| format!("{}\n", &l[6..])).collect::<String>());
    assert!(disk(&d).contains("\"Welcome\""));
    let _ = std::fs::remove_dir_all(&d);
}

fn get(port: u16, path: &str) -> (u16, String) {
    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(s, "GET {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nConnection: close\r\n\r\n", path, port).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let text = String::from_utf8_lossy(&out).to_string();
    (text[9..12].parse().unwrap(), text)
}

#[test]
fn the_live_server_neither_lists_nor_opens_the_seen_copies() {
    let d = scratch("serve");
    one(&d, "write", json!({"path": "app.up", "text": DOC, "render": false}));
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["open", d.to_str().unwrap(), "--serve"]).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let port: u16 = loop {
        let line = lines.next().unwrap().unwrap();
        if let Some(at) = line.find("127.0.0.1:") {
            break line[at + 10..].chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap();
        }
    };
    let files = get(port, "/api/files");
    let ok = get(port, "/api/file?path=app.up");
    let hidden: Vec<(u16, String)> = [
        "/api/file?path=.underpaint/seen/app.up",
        "/api/file?path=.UNDERPAINT/seen/app.up",
        "/api/file?path=./.underpaint/seen/app.up",
        "/api/asset?src=.underpaint/seen/app.up",
        "/api/render?path=.underpaint/seen/app.up",
        "/api/check?path=.underpaint/seen/app.up",
        "/api/pages?path=.underpaint/seen/app.up",
    ]
    .iter()
    .map(|p| get(port, p))
    .collect();
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(files.0, 200);
    assert!(files.1.contains("app.up") && !files.1.contains(".underpaint"), "{}", files.1);
    assert_eq!(ok.0, 200);
    for (code, body) in hidden {
        assert!(code != 200 || body.contains("\"ok\":false"), "{} {}", code, body);
    }
    let _ = std::fs::remove_dir_all(&d);
}
