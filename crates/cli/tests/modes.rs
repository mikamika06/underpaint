use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APP: &str = r##"use "underpaint:kit"

tokens modes=light,dark
  faint #333333 #2A2A2A
  wash #F8E9DD #231A15
  paper #FFFFFF #101010

screen home w=390 h=844 fill=$paper
  col page w=fill h=fill
    text hint "Only faint in the dark" color=$faint size=14
    TabBar
      TabItem icon=house label=Home active=true
      TabItem icon=user label=Profile

screen list w=390 h=844 fill=$paper
  col page w=fill h=fill
    Card "Card title" padd=1
"##;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("underpaint-modes-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn app() -> String {
    APP.replace("    Card \"Card title\" padd=1\n", "    text t \"Plain\"\n")
}

fn call(cwd: &Path, name: &str, args: Value) -> (String, bool, usize) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_underpaint")).arg("mcp").current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let msg = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}});
    writeln!(child.stdin.take().unwrap(), "{}", msg).unwrap();
    let out = child.wait_with_output().unwrap();
    let v: Value = serde_json::from_str(String::from_utf8_lossy(&out.stdout).lines().next().unwrap()).unwrap();
    let content = v["result"]["content"].as_array().unwrap();
    let text = content.iter().filter_map(|c| c["text"].as_str()).collect::<Vec<_>>().join("\n");
    let images = content.iter().filter(|c| c["type"] == "image").count();
    (text, v["result"]["isError"].as_bool().unwrap(), images)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().to_string()).collect();
    v.sort();
    v
}

#[test]
fn render_all_modes_writes_one_png_per_screen_and_mode_and_groups_defects() {
    let d = scratch("render");
    std::fs::write(d.join("a.up"), app()).unwrap();
    let (text, error, images) = call(&d, "render", json!({"path":"a.up","modes":"all","out":"final"}));
    assert!(!error, "{}", text);
    assert_eq!(images, 1);
    assert_eq!(names(&d.join("final")), ["home-dark.png", "home.png", "list-dark.png", "list.png"]);
    assert_ne!(std::fs::read(d.join("final/home.png")).unwrap(), std::fs::read(d.join("final/home-dark.png")).unwrap());
    let light = text.split("mode light:").nth(1).unwrap().split("mode dark:").next().unwrap();
    let dark = text.split("mode dark:").nth(1).unwrap();
    assert!(!light.contains("contrast"), "{}", text);
    assert!(dark.contains("contrast at home/page/hint"), "{}", text);
    assert!(text.contains("one row per mode (light, dark)"), "{}", text);
    let (checked, error, images) = call(&d, "check", json!({"path":"a.up","modes":["dark"]}));
    assert!(!error && images == 0 && checked.starts_with("mode dark:") && checked.contains("contrast"), "{}", checked);
    let (bad, error, _) = call(&d, "check", json!({"path":"a.up","modes":["sepia"]}));
    assert!(error && bad.contains("modes: light, dark"), "{}", bad);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn render_without_modes_is_unchanged_and_cli_takes_modes() {
    let d = scratch("plain");
    std::fs::write(d.join("a.up"), app()).unwrap();
    let (text, error, _) = call(&d, "render", json!({"path":"a.up","out":"board.png"}));
    assert!(!error && !text.contains("mode ") && text.contains("board of 2 screens"), "{}", text);
    assert_eq!(names(&d).iter().filter(|n| !n.starts_with('.')).collect::<Vec<_>>(), ["a.up", "board.png"]);
    let (text, error, images) = call(&d, "render", json!({"path":"a.up","out":"final"}));
    assert!(!error && images == 1 && text.contains("Wrote 2 clean PNGs") && !text.contains("mode "), "{}", text);
    assert_eq!(names(&d.join("final")), ["home.png", "list.png"]);
    assert_eq!(&std::fs::read(d.join("final/home.png")).unwrap()[1..4], b"PNG");
    let (text, error, _) = call(&d, "render", json!({"path":"a.up","screen":"list","out":"one/"}));
    assert!(!error && text.contains("Wrote 1 clean PNG "), "{}", text);
    assert_eq!(names(&d.join("one")), ["list.png"]);
    let out = Command::new(env!("CARGO_BIN_EXE_underpaint")).args(["render", "a.up", "--modes", "all", "-o", "shots"]).current_dir(&d).output().unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(names(&d.join("shots")).len(), 4);
    let _ = std::fs::remove_dir_all(&d);
}

fn patch(d: &Path, ops: Value) -> (String, bool) {
    let (text, error, _) = call(d, "patch", json!({"path":"a.up","ops":ops,"render":false}));
    (text, error)
}

#[test]
fn a_wrong_layer_fails_the_patch_and_names_the_right_one() {
    let d = scratch("layer");
    std::fs::write(d.join("a.up"), app()).unwrap();
    let before = std::fs::read_to_string(d.join("a.up")).unwrap();
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/TabBar/TabItem[1]","props":{"text.color":"$accent","icon.color":"$accent"}}]));
    assert!(error, "{}", text);
    assert!(text.contains("TabItem has no \"icon.color\". Did you mean \"glyph.color\"?"), "{}", text);
    assert!(text.contains("Parameters: icon, label, active=false|true."), "{}", text);
    assert!(text.contains("Layers: glyph (icon: glyph.color glyph.size)"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/TabBar","props":{"TabItem.text.color":"$accent"}}]));
    assert!(error && text.contains("TabBar has no \"TabItem.text.color\"") && text.contains("TabItem[1], TabItem[2]"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/TabBar/TabItem[1]","props":{"glyph.colour":"#000"}}]));
    assert!(error && text.contains("Did you mean \"glyph.color\"?"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/TabBar/TabItem[1]","props":{"actve":true}}]));
    assert!(error && text.contains("Did you mean \"active\"?"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/hint","props":{"colr":"#000"}}]));
    assert!(error && text.contains("Did you mean \"color\"?"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"unset","path":"home/page/hint","props":["icon.color"]}]));
    assert!(error && text.contains("has no \"icon.color\""), "{}", text);
    assert_eq!(std::fs::read_to_string(d.join("a.up")).unwrap(), before);
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/TabBar/TabItem[1]","props":{"glyph.color":"$accent","text.color":"$accent","w":72,"active":false}},{"op":"unset","path":"home/page/hint","props":["italic"]}]));
    assert!(!error, "{}", text);
    assert!(std::fs::read_to_string(d.join("a.up")).unwrap().contains("glyph.color=$accent"), "{}", text);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_bad_prop_already_in_the_file_can_still_be_removed() {
    let d = scratch("remove");
    std::fs::write(d.join("a.up"), APP).unwrap();
    let (text, error) = patch(&d, json!([{"op":"set","path":"list/page/Card","props":{"padd":null}}]));
    assert!(!error, "{}", text);
    assert!(!std::fs::read_to_string(d.join("a.up")).unwrap().contains("padd"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_path_lists_the_closest_children_first() {
    let d = scratch("path");
    std::fs::write(d.join("a.up"), app()).unwrap();
    let (text, error) = patch(&d, json!([{"op":"set","path":"home/page/hnt","props":{"w":10}}]));
    assert!(error && text.contains("children are: hint, TabBar"), "{}", text);
    let (text, error) = patch(&d, json!([{"op":"delete","path":"lis/page"}]));
    assert!(error && text.contains("screens: list, home"), "{}", text);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn replace_forgives_column_spacing_and_shows_the_closest_lines() {
    let d = scratch("replace");
    std::fs::write(d.join("a.up"), app()).unwrap();
    call(&d, "write", json!({"path":"a.up","text":app(),"render":false}));
    let src = std::fs::read_to_string(d.join("a.up")).unwrap();
    let wash = src.lines().find(|l| l.contains("wash")).unwrap();
    let find = "  wash.base    #F8E9DD  #231A15\n".replace("wash.base", "wash");
    assert!(!src.contains(&find), "{}", wash);
    let (text, error) = patch(&d, json!([{"op":"replace","find":find,"with":"  tab.active   #C2410C  #FDA872\n  wash   #F8E9DD  #231A15\n"}]));
    assert!(!error && text.contains("matched ignoring the column spacing"), "{}", text);
    assert!(std::fs::read_to_string(d.join("a.up")).unwrap().contains("tab.active"));
    let (text, error) = patch(&d, json!([{"op":"replace","find":"  wash.base    #F8E9DD  #231A15\n","with":"x"}]));
    assert!(error && text.contains("matched 0 times. Closest lines:\n  line "), "{}", text);
    assert!(text.contains("wash"), "{}", text);
    let _ = std::fs::remove_dir_all(&d);
}
