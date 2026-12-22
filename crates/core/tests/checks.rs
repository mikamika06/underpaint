use underpaint_core::{Engine, Report};

fn report(src: &str) -> Report {
    let eng = Engine::new();
    let loaded = eng.parse(src, None).expect("parse");
    let scenes = eng.scenes(&loaded);
    eng.check(&scenes[0])
}

fn has(r: &Report, check: &str, path_suffix: &str) -> bool {
    r.defects.iter().any(|d| d.check == check && d.path.ends_with(path_suffix))
}

fn checks(r: &Report) -> Vec<String> {
    r.defects.iter().map(|d| format!("{} {} {}", d.check, d.path, d.message)).collect()
}

#[test]
fn clean_screen_has_no_defects() {
    let r = report(
        "screen A w=390 h=300\n  col page w=fill pad=24 gap=16\n    text title \"Hello\" size=24 weight=700\n    text body \"A paragraph of text that wraps nicely inside the column.\" w=fill\n    row btn h=48 px=16 align=center justify=center fill=#2563EB radius=8 role=button\n      text \"Continue\" color=#FFFFFF weight=600\n",
    );
    assert!(r.defects.is_empty(), "{:?}", checks(&r));
}

#[test]
fn login_demo_reports_exactly_overflow_and_contrast() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/login.up")).unwrap();
    let r = report(&src);
    assert_eq!(r.defects.len(), 2, "{:?}", checks(&r));
    let o = r.defects.iter().find(|d| d.check == "overflow").unwrap();
    assert!(o.path.ends_with("signin/label"));
    assert!((o.px.unwrap() - 14.0).abs() < 0.5, "{:?}", o.px);
    let c = r.defects.iter().find(|d| d.check == "contrast").unwrap();
    assert!((c.ratio.unwrap() - 2.1).abs() < 0.1);
    let fixed = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../demo/login-fixed.up")).unwrap();
    assert!(report(&fixed).defects.is_empty());
}

#[test]
fn overflow_of_hug_text_in_fixed_button() {
    let r = report("screen A w=390 h=200\n  row b w=60 h=44 role=button fill=#111111\n    text l \"A much longer label\" color=#FFFFFF\n");
    assert!(has(&r, "overflow", "b/l"), "{:?}", checks(&r));
}

#[test]
fn wrapped_text_too_tall_for_fixed_height() {
    let r = report("screen A w=390 h=300\n  col c w=200 h=40\n    text t \"one two three four five six seven eight nine ten eleven\" w=fill\n");
    assert!(has(&r, "overflow", "c/t"), "{:?}", checks(&r));
}

#[test]
fn clipped_and_truncated() {
    let r = report("screen A w=390 h=300\n  row c w=80 h=30 clip=true\n    text t \"Clipped label here\"\n  text u \"Truncated text that is long enough to need three lines\" w=120 maxlines=1\n");
    assert!(has(&r, "clipped", "c/t"), "{:?}", checks(&r));
    assert!(has(&r, "truncated", "A/u"), "{:?}", checks(&r));
}

#[test]
fn abs_badge_overlaps_title() {
    let r = report("screen A w=390 h=300\n  col card w=300 pad=16\n    text title \"Account settings\" size=20\n    row badge pos=abs x=60 y=18 px=6 fill=#EF4444 radius=8\n      text \"New\" size=12 color=#FFFFFF\n");
    assert!(r.defects.iter().any(|d| d.check == "overlap"), "{:?}", checks(&r));
}

#[test]
fn stack_layering_is_not_an_overlap() {
    let r = report("screen A w=390 h=300\n  stack s w=48 h=48 align=start justify=end\n    icon bell \"bell\" size=40 color=#111111\n    row badge px=4 fill=#EF4444 radius=8\n      text \"3\" size=11 color=#FFFFFF\n");
    assert!(!r.defects.iter().any(|d| d.check == "overlap"), "{:?}", checks(&r));
}

#[test]
fn contrast_uses_the_real_background() {
    let r = report("screen A w=390 h=300 fill=#111827\n  col card pad=16 fill=#FFFFFF\n    text dark \"Dark on white\" color=#111827\n  text light \"Grey on dark\" color=#374151\n");
    assert!(!has(&r, "contrast", "dark"), "{:?}", checks(&r));
    assert!(has(&r, "contrast", "light"), "{:?}", checks(&r));
    let big = report("screen A w=390 h=300\n  text big \"Large text\" size=24 color=#949494\n  text small \"Small text\" size=14 color=#949494\n");
    assert!(!has(&big, "contrast", "big"), "{:?}", checks(&big));
    assert!(has(&big, "contrast", "small"), "{:?}", checks(&big));
}

#[test]
fn touch_targets_and_labels() {
    let r = report("screen A w=390 h=300\n  row close w=32 h=32 role=button align=center justify=center\n    icon \"x\" size=20\n");
    assert!(has(&r, "touch-target", "close"), "{:?}", checks(&r));
    assert!(has(&r, "alt-text", "close"), "{:?}", checks(&r));
    let ok = report("screen A w=390 h=300\n  row close w=44 h=44 role=button label=\"Close\" align=center justify=center\n    icon \"x\" size=20\n");
    assert!(ok.defects.is_empty(), "{:?}", checks(&ok));
}

#[test]
fn off_grid_and_spacing() {
    let r = report("screen A w=390 h=600\n  col list w=fill gap=0\n    row r1 w=fill py=12 px=16\n      text \"One\"\n    row r2 w=fill py=12 px=16\n      text \"Two\"\n    row r3 w=fill py=14 px=16\n      text \"Three\"\n    row r4 w=fill py=12 px=16\n      text \"Four\"\n  col odd pad=13\n    text \"x\"\n");
    assert!(has(&r, "spacing", "r3"), "{:?}", checks(&r));
    assert!(has(&r, "off-grid", "odd"), "{:?}", checks(&r));
}

#[test]
fn spacer_gaps_inconsistent() {
    let r = report("screen A w=390 h=600\n  col c w=fill\n    text \"a\"\n    spacer h=16\n    text \"b\"\n    rect h=16\n    text \"c\"\n    rect h=12\n    text \"d\"\n    rect h=16\n    text \"e\"\n");
    assert!(r.defects.iter().any(|d| d.check == "spacing"), "{:?}", checks(&r));
}

#[test]
fn outside_the_screen_and_alt() {
    let r = report("screen A w=390 h=300\n  row cards gap=16 pad=16\n    col a w=160 h=100 fill=#EEEEEE\n    col b w=160 h=100 fill=#EEEEEE\n    col c w=160 h=100 fill=#EEEEEE\n  image photo \"missing.png\" w=100 h=60\n");
    assert!(r.defects.iter().any(|d| (d.check == "outside" || d.check == "overflow") && d.path.ends_with("A/cards")), "{:?}", checks(&r));
    assert!(has(&r, "alt-text", "photo"), "{:?}", checks(&r));
    assert!(has(&r, "missing-image", "photo"), "{:?}", checks(&r));
}

#[test]
fn unknown_property_is_reported() {
    let r = report("screen A w=390 h=300\n  col c paddin=8\n    icon \"no-such-icon\"\n");
    assert!(r.defects.iter().filter(|d| d.check == "syntax").count() >= 2, "{:?}", checks(&r));
}

#[test]
fn components_overrides_and_slots() {
    let eng = Engine::new();
    let src = "component Card title=\"T\"\n  col card pad=16 gap=8 fill=#FFFFFF\n    text head \"{title}\" weight=600\n    col slot gap=4\n\nscreen A w=390 h=400\n  col page pad=16 gap=12\n    Card one \"First\" head.color=#B91C1C\n      text \"Body one\"\n    Card two title=\"Second\"\n";
    let loaded = eng.parse(src, None).unwrap();
    let scenes = eng.scenes(&loaded);
    let s = &scenes[0];
    let head = s.find("A/page/one/head").expect("head");
    assert_eq!(s.nodes[head].el.text.as_deref(), Some("First"));
    assert!((s.nodes[head].el.color.r - 0xB9 as f32 / 255.0).abs() < 0.01);
    assert!(s.find("A/page/one/slot/text").is_some());
    let h2 = s.find("A/page/two/head").unwrap();
    assert_eq!(s.nodes[h2].el.text.as_deref(), Some("Second"));
}

#[test]
fn bare_slot_line_and_text_padding() {
    let eng = Engine::new();
    let src = "component Card\n  col card pad=16 gap=8\n    text head \"Head\"\n    slot\n    text foot \"Foot\"\n\nscreen A w=390 h=400\n  Card one\n    text body \"Body\"\n  text pl=16 \"Padded\"\n";
    let loaded = eng.parse(src, None).unwrap();
    let scenes = eng.scenes(&loaded);
    let s = &scenes[0];
    let body = s.find("A/one/body").expect("slot child");
    let foot = s.find("A/one/foot").unwrap();
    assert!(s.nodes[body].rect.y < s.nodes[foot].rect.y);
    let r = eng.check(s);
    assert!(r.defects.iter().any(|d| d.check == "syntax" && d.message.contains("padding")), "{:?}", checks(&r));
    assert_eq!(r.defects.iter().filter(|d| d.check == "syntax").count(), 1, "{:?}", checks(&r));
}

#[test]
fn clipped_deep_inside_a_clipping_card() {
    let r = report("screen A w=390 h=300\n  col card w=200 h=60 pad=12 clip=true fill=#FFFFFF\n    row top w=fill\n      col copy w=fill\n        text t \"A long description that wraps onto a second and a third line\" w=fill\n");
    assert!(has(&r, "clipped", "copy/t"), "{:?}", checks(&r));
}

#[test]
fn scrim_covered_text_is_not_a_contrast_error() {
    let r = report("screen A w=390 h=400\n  stack root w=fill h=fill align=center justify=center\n    col behind w=fill h=fill pad=16\n      text \"Behind\" color=#475569\n    rect scrim w=fill h=fill fill=#0F172A99\n    col dialog w=300 pad=24 fill=#FFFFFF radius=16\n      text \"Delete?\" color=#0F172A\n");
    assert!(!r.defects.iter().any(|d| d.check == "contrast"), "{:?}", checks(&r));
    assert!(!r.defects.iter().any(|d| d.check == "overflow"), "{:?}", checks(&r));
}

#[test]
fn instance_that_drifts_from_its_component() {
    let r = report("component Item label=\"x\"\n  row w=fill px=16 py=12\n    text \"{label}\"\n\nscreen A w=390 h=600\n  col a w=fill\n    Item one \"One\"\n    divider\n    Item two \"Two\"\n  col b w=fill\n    Item three \"Three\"\n    divider\n    Item four \"Four\" py=16\n");
    assert!(has(&r, "spacing", "four"), "{:?}", checks(&r));
}

#[test]
fn emoji_without_glyph_is_reported() {
    let r = report("screen A w=390 h=100\n  text t \"Hello \u{1F44B}\"\n  text u \"Price \u{20AC}9 \u{2192} done\"\n");
    assert!(has(&r, "syntax", "A/t"), "{:?}", checks(&r));
    assert!(!has(&r, "syntax", "A/u"), "{:?}", checks(&r));
}
