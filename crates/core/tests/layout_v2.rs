use underpaint_core::layout::{self, LayoutCtx, Rect, Scene};
use underpaint_core::model::{self, Screen};
use underpaint_core::{ast, rtree, Engine};

fn no_images(_: &str) -> Result<Vec<u8>, String> {
    Err("no images".into())
}

fn screens(src: &str) -> Vec<Screen> {
    let doc = ast::parse(src).unwrap_or_else(|e| panic!("parse: {}", e));
    model::resolve(&doc)
}

fn at(src: &str, w: Option<f32>) -> Scene {
    let eng = Engine::new();
    let ctx = LayoutCtx { text: &eng.text, loader: &no_images };
    let s = screens(src).remove(0);
    match w {
        Some(w) => layout::layout_at_width(&s, &ctx, w),
        None => layout::build_scene(&s, &ctx),
    }
}

fn rect(s: &Scene, path: &str) -> Rect {
    s.nodes.iter().find(|n| n.path == path).unwrap_or_else(|| panic!("no node {}; have {:?}", path, s.nodes.iter().map(|n| n.path.clone()).collect::<Vec<_>>())).rect
}

fn close(r: Rect, want: [f32; 4]) {
    let got = [r.x, r.y, r.w, r.h];
    for k in 0..4 {
        assert!((got[k] - want[k]).abs() < 0.05, "got {:?}, want {:?}", got, want);
    }
}

fn errors(s: &Scene) -> Vec<String> {
    s.diags.iter().filter(|d| d.error).map(|d| format!("{}: {}", d.line, d.msg)).collect()
}

const FREE: &str = r#"screen Free w=400 h=300 layout=none
  rect tl x=16 y=16 w=40 h=40 fill=#111111
  rect tr x=344 y=16 w=40 h=40 ch=right fill=#222222
  rect bar x=16 y=100 w=368 h=8 ch=lr fill=#333333
  rect mid x=180 y=200 w=40 h=40 ch=center fill=#444444
  rect sc x=100 y=250 w=100 h=20 ch=scale fill=#555555
"#;

#[test]
fn free_frame_places_children_and_constraints_follow_a_new_width() {
    let s = at(FREE, None);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    close(rect(&s, "Free/tl"), [16.0, 16.0, 40.0, 40.0]);
    close(rect(&s, "Free/tr"), [344.0, 16.0, 40.0, 40.0]);
    close(rect(&s, "Free/bar"), [16.0, 100.0, 368.0, 8.0]);
    let wide = at(FREE, Some(600.0));
    close(rect(&wide, "Free/tl"), [16.0, 16.0, 40.0, 40.0]);
    close(rect(&wide, "Free/tr"), [544.0, 16.0, 40.0, 40.0]);
    close(rect(&wide, "Free/bar"), [16.0, 100.0, 568.0, 8.0]);
    close(rect(&wide, "Free/mid"), [280.0, 200.0, 40.0, 40.0]);
    close(rect(&wide, "Free/sc"), [150.0, 250.0, 150.0, 20.0]);
    let narrow = at(FREE, Some(320.0));
    close(rect(&narrow, "Free/tr"), [264.0, 16.0, 40.0, 40.0]);
    close(rect(&narrow, "Free/bar"), [16.0, 100.0, 288.0, 8.0]);
}

#[test]
fn free_frame_inside_auto_layout_hugs_or_stretches() {
    let src = r#"screen S w=400 h=300
  col body w=fill gap=0
    free hug
      rect a x=10 y=10 w=50 h=20
      rect b x=40 y=60 w=30 h=30
    free wide w=fill h=40
      rect left x=0 y=0 w=50 h=20
      rect right x=150 y=0 w=50 h=20 ch=right
      rect both x=0 y=20 w=200 h=4 ch=lr
"#;
    let s = at(src, None);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    close(rect(&s, "S/body/hug"), [0.0, 0.0, 70.0, 90.0]);
    close(rect(&s, "S/body/hug/b"), [40.0, 60.0, 30.0, 30.0]);
    close(rect(&s, "S/body/wide"), [0.0, 90.0, 400.0, 40.0]);
    close(rect(&s, "S/body/wide/right"), [350.0, 90.0, 50.0, 20.0]);
    close(rect(&s, "S/body/wide/both"), [0.0, 110.0, 400.0, 4.0]);
}

#[test]
fn grid_places_cells_by_columns_spans_and_lines() {
    let src = r#"screen G w=400 h=400
  grid g w=fill cols=3 gap=10
    rect a w=fill h=40
    rect b w=fill h=40 span=2
    rect c w=fill h=90 rowspan=2
    rect d w=fill h=40 col=3 row=2
  grid t w=fill cols="100,1fr,2fr" colgap=10 rowgap=4
    rect x w=fill h=20
    rect y w=fill h=20
    rect z w=fill h=20
    rect q w=60 h=20
"#;
    let s = at(src, None);
    assert!(errors(&s).is_empty(), "{:?}", errors(&s));
    let cw = (400.0 - 20.0) / 3.0;
    close(rect(&s, "G/g/a"), [0.0, 0.0, cw, 40.0]);
    close(rect(&s, "G/g/b"), [cw + 10.0, 0.0, 2.0 * cw + 10.0, 40.0]);
    close(rect(&s, "G/g/c"), [0.0, 50.0, cw, 90.0]);
    close(rect(&s, "G/g/d"), [2.0 * cw + 20.0, 50.0, cw, 40.0]);
    let g = rect(&s, "G/g");
    let ty = g.y + g.h;
    close(rect(&s, "G/t/x"), [0.0, ty, 100.0, 20.0]);
    close(rect(&s, "G/t/y"), [110.0, ty, 280.0 / 3.0, 20.0]);
    close(rect(&s, "G/t/z"), [120.0 + 280.0 / 3.0, ty, 560.0 / 3.0, 20.0]);
    close(rect(&s, "G/t/q"), [0.0, ty + 24.0, 60.0, 20.0]);
}

#[test]
fn render_tree_reports_free_and_grid_layouts_and_rotation() {
    let src = r#"screen R w=300 h=300
  free f w=200 h=100
    rect r x=50 y=25 w=100 h=50 rotate=90 fill=#5B5BD6
  grid g cols=2 w=fill
    rect a w=fill h=10
"#;
    let doc = ast::parse(src).unwrap();
    let eng = Engine::new();
    let text = rtree::render_tree(&eng, &doc, 0, None, &no_images).unwrap();
    let t: serde_json::Value = serde_json::from_str(&text).unwrap();
    let nodes = t["nodes"].as_array().unwrap();
    let find = |p: &str| nodes.iter().find(|n| n["path"] == p).unwrap().clone();
    assert_eq!(find("R/f")["layout"]["dir"], "none");
    assert_eq!(find("R/g")["layout"]["dir"], "grid");
    let r = find("R/f/r");
    let m: Vec<f64> = r["m"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((m[0]).abs() < 1e-3 && (m[1] - 1.0).abs() < 1e-3 && (m[2] + 1.0).abs() < 1e-3, "{:?}", m);
    let bb: Vec<f64> = r["bbox"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!((bb[0] - 75.0).abs() < 0.05 && (bb[1] - 0.0).abs() < 0.05 && (bb[2] - 50.0).abs() < 0.05 && (bb[3] - 100.0).abs() < 0.05, "{:?}", bb);
}

#[test]
fn responsive_range_is_parsed_and_checked() {
    let ok = screens("screen A w=390 h=800 responsive=320..430\n  text t \"Hi\"\n");
    assert_eq!(ok[0].responsive, Some((320.0, 430.0)));
    let bad = screens("screen B w=390 h=800 responsive=430..320\n  text t \"Hi\"\n");
    assert_eq!(bad[0].responsive, None);
    assert!(bad[0].diags.iter().any(|d| d.msg.contains("responsive=320..430")), "{:?}", bad[0].diags);
    let misplaced = screens("screen C w=390 h=800\n  col c\n    rect r w=10 h=10 span=2\n");
    assert!(misplaced[0].diags.iter().any(|d| d.msg.contains("its parent is not a grid")), "{:?}", misplaced[0].diags);
}
