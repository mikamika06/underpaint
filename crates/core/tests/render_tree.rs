use serde_json::Value;
use underpaint_core::{ast, rtree, Engine};

fn tree() -> Value {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/render-tree/features.up")).unwrap();
    let doc = ast::parse(&src).unwrap();
    let eng = Engine::new();
    let text = rtree::render_tree(&eng, &doc, 0, None, &|_: &str| Err("no images".to_string())).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn node<'a>(t: &'a Value, path: &str) -> &'a Value {
    t["nodes"].as_array().unwrap().iter().find(|n| n["path"] == path).unwrap_or_else(|| panic!("no {}", path))
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn shapes_carry_geometry_and_node_paint() {
    let t = tree();
    assert!(t["diags"].as_array().unwrap().is_empty(), "{}", t["diags"]);
    let dot = node(&t, "Shapes/body/shapes/dot");
    assert_eq!(dot["kind"], "ellipse");
    assert_eq!(dot["fills"][0]["c"], "#5B5BD6FF");
    assert_eq!(dot["strokes"][0]["align"], "inside");
    assert_eq!(f(&dot["strokes"][0]["w"]), 3.0);
    let p = &dot["shape"]["paths"][0];
    assert!(p["d"].as_str().unwrap().starts_with('M') && p["fill"].is_null() && p["stroke"].is_null());
    let rule = node(&t, "Shapes/body/shapes/rule");
    assert_eq!(rule["kind"], "line");
    assert_eq!(rule["fills"].as_array().unwrap().len(), 0);
    assert_eq!(rule["strokes"][0]["align"], "center");
    assert_eq!(rule["strokes"][0]["cap"], "round");
    assert_eq!(f(&rule["w"]), 60.0);
    assert_eq!(node(&t, "Shapes/body/shapes/hex")["kind"], "polygon");
    assert_eq!(node(&t, "Shapes/body/shapes/hex")["fills"][0]["t"], "linear");
    assert_eq!(node(&t, "Shapes/body/shapes/badge")["kind"], "star");
    assert_eq!(node(&t, "Shapes/body/shapes/badge")["strokes"][0]["align"], "outside");
    assert_eq!(node(&t, "Shapes/body/shapes/tri")["kind"], "path");
}

#[test]
fn boxes_carry_strokes_effects_blend_and_transforms() {
    let t = tree();
    let a = node(&t, "Shapes/body/boxes/a");
    assert_eq!(a["fills"][0]["t"], "radial");
    assert_eq!(a["effects"][0]["t"], "drop");
    assert_eq!(node(&t, "Shapes/body/boxes/b")["strokes"][0]["dash"], serde_json::json!([6, 4]));
    assert_eq!(node(&t, "Shapes/body/boxes/c")["strokes"][0]["sides"], "bottom");
    let d = node(&t, "Shapes/body/boxes/d");
    assert_eq!(d["fills"].as_array().unwrap().len(), 2);
    assert_eq!(d["fills"][1]["c"], "#111827FF");
    assert_eq!(d["effects"][0]["t"], "inner");
    let frost = node(&t, "Shapes/body/glass/frost");
    assert_eq!(frost["effects"][0], serde_json::json!({"t": "bgblur", "r": 12}));
    assert_eq!(node(&t, "Shapes/body/glass/soft")["effects"][0], serde_json::json!({"t": "blur", "r": 6}));
    let tilt = node(&t, "Shapes/body/misc/tilt");
    let m = tilt["m"].as_array().unwrap();
    assert!((f(&m[1]) - 15f64.to_radians().sin()).abs() < 0.01, "{:?}", m);
    assert!(f(&tilt["bbox"][2]) > f(&tilt["w"]) + 5.0);
    assert_eq!(f(&node(&t, "Shapes/body/misc/faded")["opacity"]), 0.4);
    assert_eq!(node(&t, "Shapes/body/misc/mult")["blend"], "multiply");
    let rich = node(&t, "Shapes/body/rich");
    assert!(rich["text"]["runs"].as_array().unwrap().len() >= 3);
    assert!(!rich["text"]["deco"].as_array().unwrap().is_empty());
    assert!(t["fonts"].as_array().unwrap().iter().any(|k| k.as_str().unwrap().starts_with("inter-italic@") || k.as_str().unwrap().contains("italic")));
}

#[test]
fn charts_are_paths_with_their_own_paint() {
    let t = tree();
    let spend = node(&t, "Charts/body/spend");
    assert_eq!(spend["kind"], "chart");
    assert_eq!(spend["fills"].as_array().unwrap().len(), 0);
    let paths = spend["shape"]["paths"].as_array().unwrap();
    assert!(paths.iter().any(|p| p["fill"]["t"] == "linear"));
    assert!(paths.iter().any(|p| p["stroke"]["c"] == "#5B5BD6FF" && f(&p["sw"]) == 2.0));
    let bars = node(&t, "Charts/body/pair/weekly")["shape"]["paths"].as_array().unwrap().clone();
    assert_eq!(bars.len(), 7);
    let solid: Vec<&Value> = bars.iter().filter(|p| p["fill"]["c"] == "#5B5BD6FF").collect();
    assert_eq!(solid.len(), 1, "{:?}", bars);
    assert!(bars.iter().filter(|p| p["fill"]["c"] == "#5B5BD659").count() == 6, "{:?}", bars);
    assert_eq!(node(&t, "Charts/body/pair/split")["shape"]["paths"].as_array().unwrap().len(), 4);
}
