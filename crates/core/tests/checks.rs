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
    assert!(has(&r, "syntax", "A/c") && r.defects.iter().any(|d| d.check == "missing-icon"), "{:?}", checks(&r));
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

fn full(src: &str) -> Report {
    let eng = Engine::new();
    let loaded = eng.parse(src, None).expect("parse");
    let scenes = eng.scenes(&loaded);
    eng.check_loaded(&loaded, &scenes[0], None)
}

fn only<'a>(r: &'a Report, check: &str) -> Vec<&'a underpaint_core::checks::Defect> {
    r.defects.iter().filter(|d| d.check == check).collect()
}

const TOKENS: &str = "tokens\n  ink #111827\n  muted #6B7280\n  accent #2563EB\n  space.1 4\n  space.2 8\n  space.3 12\n  space.4 16\n  space.6 24\n  radius.sm 8\n  radius.md 12\n  title 24/32/700\n  body 16/24\n  small 14/20\n";

#[test]
fn icon_pinned_to_the_top_of_a_tall_title() {
    let src = "screen A w=390 h=200\n  col page w=fill pad=16\n    row head w=fill gap=8 align=start\n      icon back \"arrow-left\" size=24 color=#111827\n      text title \"Account\" size=32 weight=800 color=#111827\n";
    let r = full(src);
    let d = only(&r, "align");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert!(d[0].path.ends_with("head/back"));
    assert!(d[0].fix.contains("align=center on head"), "{}", d[0].fix);
    assert!(d[0].px.unwrap() > 3.0);
    let ok = full(&src.replace("align=start", "align=center"));
    assert!(only(&ok, "align").is_empty(), "{:?}", checks(&ok));
}

#[test]
fn price_and_unit_need_a_shared_baseline() {
    let src = "screen A w=390 h=200\n  col page w=fill pad=16\n    row price gap=4 align=end\n      text amount \"$24\" size=40 weight=700 color=#111827\n      text per \"/ month\" size=14 color=#6B7280\n";
    let r = full(src);
    let d = only(&r, "align");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert!(d[0].fix.contains("align=baseline"), "{}", d[0].fix);
    assert!(only(&full(&src.replace("align=end", "align=baseline")), "align").is_empty());
}

#[test]
fn button_label_off_centre_and_badge_detached() {
    let src = "screen A w=390 h=300\n  col page w=fill pad=16 gap=24\n    row pay w=96 h=44 px=16 fill=#DC2626 radius=8 align=end justify=start role=button\n      text \"Pay\" size=13 weight=700 color=#FFFFFF\n    col card w=fill h=120 pad=16 radius=12 fill=#F3F4F6\n      text \"Pro\" size=16 color=#111827\n      row badge pos=abs x=16 y=-30 h=22 px=8 radius=11 fill=#2563EB align=center\n        text \"Popular\" size=12 color=#FFFFFF\n";
    let r = full(src);
    assert!(has(&r, "align", "pay"), "{:?}", checks(&r));
    let pay = r.defects.iter().find(|d| d.check == "align" && d.path.ends_with("pay")).unwrap();
    assert!(pay.fix.contains("align=center") || pay.fix.contains("justify=center"), "{}", pay.fix);
    let badge = r.defects.iter().find(|d| d.check == "align" && d.path.ends_with("badge")).expect("badge");
    assert!(badge.message.contains("detached"), "{}", badge.message);
    assert!(badge.fix.contains("y=-11"), "{}", badge.fix);
}

#[test]
fn one_left_edge_off_the_column() {
    let src = "screen A w=390 h=300\n  col page w=fill pad=16 gap=8\n    text a \"Name\" size=14 color=#111827\n    text b \"Email\" size=14 color=#111827\n    row c pl=2\n      text \"Phone\" size=14 color=#111827\n    text d \"Address\" size=14 color=#111827\n";
    let r = full(src);
    assert!(has(&r, "align", "c/text") || has(&r, "align", "c"), "{:?}", checks(&r));
}

#[test]
fn spacing_radius_and_type_off_the_tokens() {
    let src = format!("{}screen A w=390 h=hug\n  col page w=fill pad=$space.4 gap=18\n    text t \"Title\" style=$title color=$ink\n    text b \"Body\" size=18 lh=24 color=$ink\n    col card w=fill h=80 pad=$space.4 radius=10 fill=#F3F4F6\n      text \"Card\" style=$body color=$ink\n", TOKENS);
    let r = full(&src);
    let s = only(&r, "scale");
    assert!(s.iter().any(|d| d.path.ends_with("page") && d.fix.contains("$space")), "{:?}", checks(&r));
    assert!(s.iter().any(|d| d.path.ends_with("card") && d.fix.contains("$radius")), "{:?}", checks(&r));
    assert!(s.iter().any(|d| d.path.ends_with("page/b") && d.message.contains("18 px")), "{:?}", checks(&r));
    let none = full("screen A w=390 h=hug\n  col page w=fill pad=16 gap=18\n    text \"x\" size=18\n");
    assert!(only(&none, "scale").is_empty(), "{:?}", checks(&none));
}

#[test]
fn rhythm_mixed_gaps_touching_radii_and_button_heights() {
    let src = "screen A w=390 h=hug\n  col page w=fill pad=16 gap=0\n    text intro \"Manage your money in one place.\" w=fill size=16 color=#374151\n    row cards w=fill gap=8\n      col a w=fill h=72 pad=12 fill=#EEF2FF radius=2\n        text \"Balance\" size=12 color=#374151\n      col b w=fill h=72 pad=12 fill=#FEF3C7 radius=24\n        text \"Savings\" size=12 color=#374151\n    row actions w=fill gap=8 pt=16\n      row pay w=fill h=44 fill=#DC2626 radius=8 align=center justify=center role=button\n        text \"Pay\" size=14 color=#FFFFFF\n      row send w=fill h=52 fill=#15803D radius=8 align=center justify=center role=button\n        text \"Send\" size=14 color=#FFFFFF\n    col list w=fill gap=0\n      text one \"One\" size=14 color=#111827\n      row r2 pt=12\n        text \"Two\" size=14 color=#111827\n      row r3 pt=8\n        text \"Three\" size=14 color=#111827\n      row r4 pt=10\n        text \"Four\" size=14 color=#111827\n";
    let r = full(src);
    let d = only(&r, "rhythm");
    assert!(d.iter().any(|x| x.path.ends_with("intro") && x.message.contains("touches")), "{:?}", checks(&r));
    assert!(d.iter().any(|x| x.path.contains("cards/") && x.message.contains("radius")), "{:?}", checks(&r));
    assert!(d.iter().any(|x| x.path.contains("actions/") && x.message.contains("tall")), "{:?}", checks(&r));
    assert!(d.iter().any(|x| x.path.ends_with("list") && x.message.contains("all different")), "{:?}", checks(&r));
}

#[test]
fn one_highlighted_card_is_not_a_rhythm_defect() {
    let card = |name: &str, extra: &str, lines: usize| {
        let mut s = format!("      col {} w=fill pad=24 gap=12 radius=16 stroke=#E5E7EB{}\n        text \"Plan\" size=20 weight=700 color=#111827\n", name, extra);
        for i in 0..lines {
            s.push_str(&format!("        text \"Feature {}\" size=14 color=#374151\n", i));
        }
        s
    };
    let src = format!("screen A w=1440 h=hug\n  col page w=fill pad=48\n    row plans w=fill gap=24 align=center\n{}{}{}", card("a", "", 4), card("b", " fill=#EEF2FF stroke=2,#2563EB shadow=0,8,24,#2563EB33", 6), card("c", "", 4));
    let r = full(&src);
    assert!(only(&r, "rhythm").is_empty() && only(&r, "spacing").is_empty(), "{:?}", checks(&r));
}

#[test]
fn responsive_range_reports_the_breaking_width() {
    let src = "screen A w=390 h=hug responsive=320..430\n  col page w=fill pad=16\n    row bar w=fill justify=between\n      text \"Back\" size=16\n      row tools w=300 h=44\n        text \"Tools\" size=16\n";
    let r = full(src);
    let d = only(&r, "responsive");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert_eq!(d[0].severity, underpaint_core::checks::Severity::Error);
    assert_eq!(d[0].needed, Some(320.0));
    assert!(d[0].message.contains("320"), "{}", d[0].message);
    assert!(only(&full(&src.replace("w=300", "w=200")), "responsive").is_empty());
}

#[test]
fn hierarchy_weak_heading_and_too_many_sizes() {
    let weak = "screen A w=390 h=hug\n  col page w=fill pad=16 gap=8\n    text title \"Your trips\" size=17 color=#111827\n    text p1 \"Three bookings this month, the next one is on Friday in Lisbon.\" w=fill size=16 color=#374151\n    text p2 \"Check in opens a day before departure.\" w=fill size=16 color=#374151\n";
    let r = full(weak);
    assert!(has(&r, "hierarchy", "title"), "{:?}", checks(&r));
    assert!(!has(&full(&weak.replace("size=17", "size=24 weight=700")), "hierarchy", "title"));
    let mut many = String::from("screen A w=390 h=hug\n  col page w=fill pad=16 gap=8\n");
    for (i, s) in [11, 12, 13, 14, 16, 18, 20, 28].iter().enumerate() {
        many.push_str(&format!("    text t{} \"Size {}\" size={}\n", i, s, s));
    }
    let r = full(&many);
    assert!(only(&r, "hierarchy").iter().any(|d| d.message.contains("8 font sizes")), "{:?}", checks(&r));
}

#[test]
fn palette_one_off_near_a_token() {
    let src = format!("{}screen A w=390 h=hug\n  col page w=fill pad=16 gap=8\n    text a \"Title\" style=$title color=$ink\n    text b \"Total\" style=$body color=#121828\n    text c \"Brand\" style=$body color=#9333EA\n", TOKENS);
    let r = full(&src);
    let d = only(&r, "palette");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert!(d[0].path.ends_with("page/b") && d[0].fix.contains("$ink"), "{:?}", checks(&r));
}

#[test]
fn measure_long_and_short_lines() {
    let long = "screen A w=1440 h=hug\n  col page w=fill pad=48\n    text note \"Most of the growth this month came from customers who moved from the monthly plan to the yearly plan after the upgrade prompt went live, while new sign-ups stayed close to the November average.\" w=fill size=16 color=#111827\n";
    let r = full(long);
    let d = only(&r, "measure");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert!(d[0].fix.contains("maxw="), "{}", d[0].fix);
    let short = "screen A w=390 h=hug\n  col page w=fill pad=16\n    text q \"A line on the map is a promise the bus never made to anyone.\" w=90 size=16 color=#111827\n";
    assert_eq!(only(&full(short), "measure").len(), 1);
}

#[test]
fn phone_safe_areas() {
    let src = "screen A w=393 h=852\n  col page w=fill h=fill px=16 pt=16 pb=8 justify=between\n    text title \"Wallet\" size=28 weight=700 color=#111827\n    row cta w=fill h=48 fill=#111827 radius=12 align=center justify=center role=button\n      text \"Pay\" size=16 color=#FFFFFF\n";
    let r = full(src);
    let d = only(&r, "safe-area");
    assert_eq!(d.len(), 2, "{:?}", checks(&r));
    assert!(d.iter().any(|x| x.path.ends_with("title") && x.message.contains("54 px")), "{:?}", checks(&r));
    assert!(d.iter().any(|x| x.path.ends_with("cta") && x.message.contains("34 px")), "{:?}", checks(&r));
    let ok = src.replace("pt=16 pb=8", "pt=62 pb=34");
    assert!(only(&full(&ok), "safe-area").is_empty(), "{:?}", checks(&full(&ok)));
    let drawn = src.replace("    text title", "    row status w=fill h=54 px=32 align=center\n      text \"9:41\" size=16 weight=600\n    text title").replace("pt=16", "pt=0");
    assert!(!only(&full(&drawn), "safe-area").iter().any(|d| d.message.contains("status bar")), "{:?}", checks(&full(&drawn)));
    assert!(only(&full(&src.replace("h=852", "h=hug").replace(" h=fill px", " px")), "safe-area").is_empty());
}

#[test]
fn content_bunched_at_the_top() {
    let src = "screen A w=390 h=844\n  col page w=fill h=fill px=16 pt=60 gap=16\n    text title \"Done\" size=28 weight=700 color=#111827\n    text \"Your booking is confirmed.\" size=16 color=#374151\n";
    let r = full(src);
    let d = only(&r, "balance");
    assert_eq!(d.len(), 1, "{:?}", checks(&r));
    assert!(d[0].marks.iter().any(|m| m.to_json()["kind"] == "measure"));
    assert!(only(&full(&src.replace("pt=60 gap=16", "pt=60 gap=16 justify=center")), "balance").is_empty());
}

#[test]
fn desktop_targets_default_to_24() {
    let src = "screen A w=1440 h=900\n  col page w=fill pad=32\n    row btn h=32 px=12 radius=6 fill=#111827 align=center role=button\n      text \"Export\" size=14 color=#FFFFFF\n";
    assert!(only(&full(src), "touch-target").is_empty(), "{:?}", checks(&full(src)));
    assert_eq!(only(&full(&src.replace("h=900", "h=900 target=44")), "touch-target").len(), 1);
    assert_eq!(only(&full(&src.replace("w=1440 h=900", "w=390 h=844")), "touch-target").len(), 1);
    assert_eq!(only(&full(&src.replace("w=1440 h=900", "w=1024 h=1366")), "touch-target").len(), 1);
}

#[test]
fn clean_report_says_zero_defects_found() {
    let r = full("screen A w=390 h=hug\n  col page w=fill pad=16\n    text \"Hello\" size=16\n");
    assert!(r.defects.is_empty(), "{:?}", checks(&r));
    assert!(r.to_text().contains("0 defects found"), "{}", r.to_text());
}

#[test]
fn unknown_icons_name_the_substitute_or_fail() {
    let r = report("screen A w=390 h=300\n  col c pad=16 gap=8\n    icon a \"bank\"\n    icon b \"qwzxv\"\n    icon c \"ph:banking-fill\"\n    icon d \"ph:qwzxv\"\n    icon e \"heart\"\n    icon f \"ph:heart\"\n");
    let at = |p: &str| r.defects.iter().find(|d| d.check == "missing-icon" && d.path.ends_with(p));
    let a = at("c/a").unwrap();
    assert!(a.severity == underpaint_core::Severity::Warning && a.message.contains("\"bank\"") && a.message.contains("\"landmark\""), "{}", a.message);
    for p in ["c/b", "c/d"] {
        let d = at(p).unwrap();
        assert!(d.severity == underpaint_core::Severity::Error, "{}", d.message);
        assert_eq!(d.fix.split(": ").nth(1).unwrap().split(", ").count(), 3, "{}", d.fix);
    }
    assert!(at("c/d").unwrap().fix.contains("ph:"), "{}", at("c/d").unwrap().fix);
    let c = at("c/c").unwrap();
    assert!(c.severity == underpaint_core::Severity::Warning && c.message.contains("ph:banking-fill"), "{}", c.message);
    assert!(at("c/e").is_none() && at("c/f").is_none());
    assert!(!r.defects.iter().any(|d| d.check == "syntax"), "{:?}", checks(&r));
}

#[test]
fn grid_cells_are_rows_and_columns_not_a_column() {
    let cards = "      col a pad=12 gap=8 fill=#F3F4F6 w=fill\n        text \"One\" size=16\n        text \"Two\"\n      col b pad=12 gap=8 fill=#F3F4F6 w=fill\n        text \"One\" size=16\n        text \"Two\"\n      col c pad=12 gap=8 fill=#F3F4F6 w=fill\n        text \"One\" size=16\n        text \"Two\"\n      col d pad=12 gap=8 fill=#F3F4F6 w=fill\n        text \"One\" size=16\n        text \"Two\"\n";
    let clean = report(&format!("screen A w=390 h=hug ignore=safe-area\n  col p w=fill pad=16\n    grid g cols=2 gap=16 w=fill\n{}", cards));
    assert!(clean.defects.is_empty(), "{:?}", checks(&clean));
    let narrow = cards.replacen("col d pad=12 gap=8 fill=#F3F4F6 w=fill", "col d pad=12 gap=8 fill=#F3F4F6 w=100", 1);
    let r = report(&format!("screen A w=390 h=hug ignore=safe-area\n  col p w=fill pad=16\n    grid g cols=2 gap=16 w=fill\n{}", narrow));
    assert!(has(&r, "rhythm", "g/d"), "{:?}", checks(&r));
}

#[test]
fn free_frames_skip_spacing_rules() {
    let r = report("screen A w=390 h=300 ignore=safe-area\n  free f w=390 h=300\n    rect a x=13 y=17 w=51 h=33 fill=#93C5FD\n    rect b x=83 y=21 w=47 h=33 fill=#93C5FD\n    rect c x=141 y=29 w=63 h=33 fill=#93C5FD\n    text t \"Loose\" x=15 y=59\n");
    assert!(!r.defects.iter().any(|d| matches!(d.check, "off-grid" | "spacing" | "rhythm")), "{:?}", checks(&r));
}

#[test]
fn negative_gaps_used_for_overlap_are_not_defects() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/corpus-clean/c17-overlap-avatar.up")).unwrap();
    let r = report(&src);
    assert!(r.defects.is_empty(), "{:?}", checks(&r));
    let r = report("screen A w=390 h=300 ignore=safe-area\n  col c w=fill pad=16 gap=-20\n    text a \"First line of text\"\n    rect b w=200 h=60 fill=#93C5FD\n");
    assert!(has(&r, "overlap", "c/a") || has(&r, "overlap", "c/b"), "{:?}", checks(&r));
}

#[test]
fn more_than_three_font_families() {
    let three = "screen A w=390 h=300 ignore=safe-area\n  col c w=fill pad=16 gap=8\n    text a \"Heading\" font=\"Fraunces\" size=24\n    text b \"Body\" font=Geist\n    text d \"More body\" font=geist\n    text e \"Code\" font=\"JetBrains Mono\"\n";
    assert!(!has(&report(three), "hierarchy", "c/e"), "{:?}", checks(&report(three)));
    let four = format!("{}    text f \"Default face\"\n", three);
    let r = report(&four);
    assert!(r.defects.iter().any(|d| d.check == "hierarchy" && d.message.starts_with("4 font families")), "{:?}", checks(&r));
}
