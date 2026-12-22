use underpaint_core::ast;
use underpaint_core::Engine;

const BROKEN: &str = r#"tokens modes=light,dark
  bg #FFFFFF #000000 #333333
  ink #111111 #EEEEEE

styles
  card fill=$bg radius=12
  "oops" size=3

text stray "I am at the top level"

component Chip label="Chip"
  row root pad=8
    text "{label}"
  when
    root.fill=#000

screen Home w=390 h=844
  col body pad=16
    text title "Unclosed
    row actions gap=8
       text a "A"
      text b "B"
    text c "C" "D"
    text ok "Fine"

screen Two w=390 h=844
  row r gap=8 broken
"#;

#[test]
fn parser_reports_every_error_in_one_pass_and_keeps_the_rest() {
    let (doc, errs) = ast::parse_all(BROKEN);
    let lines: Vec<usize> = errs.iter().map(|e| e.line).collect();
    assert_eq!(lines, vec![2, 7, 9, 14, 19, 22, 23, 27], "{:#?}", errs);
    assert!(errs[0].msg.contains("3 values") && errs[0].msg.contains("2 modes"), "{}", errs[0].msg);
    assert!(errs[2].msg.contains("found `text`"), "{}", errs[2].msg);
    assert!(errs[3].msg.contains("when needs at least one condition"), "{}", errs[3].msg);
    assert!(errs[4].msg.contains("unterminated string"), "{}", errs[4].msg);
    assert!(errs[5].msg.contains("indentation does not match"), "{}", errs[5].msg);
    assert!(errs[6].msg.contains("only one quoted string"), "{}", errs[6].msg);
    assert!(errs[7].msg.contains("unexpected `broken`"), "{}", errs[7].msg);
    assert_eq!(doc.pages[0].children.len(), 2);
    assert_eq!(doc.components.len(), 1);
    assert_eq!(doc.styles.items.len(), 1);
    let first = ast::parse(BROKEN).unwrap_err();
    assert_eq!(first.line, 2);
}

#[test]
fn engine_parse_all_reports_missing_imports_with_their_line() {
    let eng = Engine::new();
    let (loaded, errs) = eng.parse_all("use \"nope.up\"\nscreen A w=10 h=10\n  text \"x\" \"y\"\n", Some(std::path::Path::new("/nonexistent")));
    assert_eq!(errs.len(), 2, "{:?}", errs);
    assert_eq!(errs[0].line, 1);
    assert!(errs[0].msg.starts_with("use \"nope.up\""));
    assert_eq!(errs[1].line, 3);
    assert_eq!(loaded.doc.pages.len(), 1);
}

#[test]
fn resolver_reports_all_css_habits_with_the_right_name() {
    let src = r#"screen S w=390 h=844
  col c border-radius=12px box-shadow="0 4px 12px #0000001A" margin=8 display=flex background-color=#FFFFFF
    text t "Hi" font-size=14 colour=#111111 fontWeight=600 text-transform=uppercase
    row r padding="16px 24px" justify-content=space-between align-items=center mr=-8 gap=8px
    rect x1 w=10px h=10 z-index=2 cursor=pointer
"#;
    let eng = Engine::new();
    let loaded = eng.parse(src, None).unwrap();
    let scenes = eng.scenes(&loaded);
    let msgs: Vec<String> = scenes[0].diags.iter().filter(|d| d.error).map(|d| format!("{}: {}", d.line, d.msg)).collect();
    let want = [
        ("border-radius", "write radius=12"),
        ("box-shadow", "shadow=0,4,12,#0000001A"),
        ("margin=8", "there is no margin"),
        ("display=flex", "node kind sets the layout"),
        ("background-color", "write fill=#FFFFFF"),
        ("colour", "did you mean color"),
        ("fontWeight", "write weight=600"),
        ("text-transform", "case=upper"),
        ("justify-content", "write justify=between"),
        ("align-items", "write align=center"),
        ("mr=-8", "there is no margin"),
        ("z-index", "later siblings draw on top"),
        ("cursor", "static screen"),
    ];
    for (key, hint) in want {
        assert!(msgs.iter().any(|m| m.contains(key) && m.contains(hint)), "no `{}` with `{}` in {:#?}", key, hint, msgs);
    }
    assert_eq!(msgs.len(), want.len(), "{:#?}", msgs);
    let r = scenes[0].nodes.iter().find(|n| n.path == "S/c/r").unwrap();
    assert_eq!(r.el.pad, [16.0, 24.0, 16.0, 24.0]);
    assert_eq!(r.el.gap, 8.0);
    let t = scenes[0].nodes.iter().find(|n| n.path == "S/c/t").unwrap();
    assert_eq!(t.el.font_size, 14.0);
}

#[test]
fn unknown_tokens_kinds_and_components_suggest_names() {
    let src = "tokens\n  primary #2563EB\n  surface #FFFFFF\n\ncomponent Card title=\"T\"\n  col root\n    text \"{title}\"\n\nscreen S w=390 h=844 fill=$surfce\n  colum list\n    Crad one\n    button b\n    text t \"x\" color=$primry\n";
    let eng = Engine::new();
    let scenes = eng.scenes(&eng.parse(src, None).unwrap());
    let msgs: Vec<String> = scenes[0].diags.iter().filter(|d| d.error).map(|d| d.msg.clone()).collect();
    assert!(msgs.iter().any(|m| m.contains("unknown token $surfce") && m.contains("did you mean $surface")), "{:#?}", msgs);
    assert!(msgs.iter().any(|m| m.contains("unknown token $primry") && m.contains("did you mean $primary")), "{:#?}", msgs);
    assert!(msgs.iter().any(|m| m.contains("unknown node kind `colum`") && m.contains("use col")), "{:#?}", msgs);
    assert!(msgs.iter().any(|m| m.contains("unknown node kind `button`") && m.contains("role=button")), "{:#?}", msgs);
    assert!(msgs.iter().any(|m| m.contains("unknown component Crad") && m.contains("did you mean Card")), "{:#?}", msgs);
    assert_eq!(msgs.len(), 5, "{:#?}", msgs);
    let fill = scenes[0].nodes[0].el.fill.clone();
    assert!(fill.is_some());
}

#[test]
fn a_number_as_the_first_word_says_to_quote_it() {
    let (_, errs) = underpaint_core::ast::parse_all("component Track title=\"T\" n=\"0\"\n  row root\n    text \"{n}\"\n    text \"{title}\"\n\nscreen S w=390 h=844\n  Track 1 title=\"Drizzle\"\n");
    assert_eq!(errs.len(), 1, "{:?}", errs);
    assert_eq!(errs[0].line, 7);
    assert!(errs[0].msg.contains("`1` is not a valid name") && errs[0].msg.contains("`Track \"1\"`"), "{}", errs[0].msg);
}
