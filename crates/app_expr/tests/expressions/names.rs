//! A rename never breaks an expression, and no word he sees is saved in one.

use crate::scene::{Scene, quoted};
use app_labels::text;
use app_project::schema::Choices;
use app_project::{Address, CopyTo, Expression, Family, Fault, LayerKind, Name, Span, Thing, Value};
use app_time::Frame;

#[test]
fn what_is_saved_has_no_names_in_it() {
    let mut s = Scene::new();
    let at = s.at(s.over, "rotation");
    let (blur, radius) = (quoted("effect.gaussian_blur"), quoted("param.radius"));
    let cases = [
        (
            format!("comp(\"Main\").layer(\"Box\").effect({blur})({radius})"),
            "comp(@0).layer(@1).effect(@2)(@param.radius)",
        ),
        (
            format!("var b = thisComp.layer(\"Box\");\nb.effect({blur})({radius})"),
            "var b = thisComp.layer(@0);\nb.effect(@1)(@param.radius)",
        ),
        (
            format!("var e = thisComp.layer(\"Box\").effect({blur}); e({radius}) + e({radius})"),
            "var e = thisComp.layer(@0).effect(@1); e(@param.radius) + e(@param.radius)",
        ),
        (
            format!("thisComp.layer(2).effect({blur})({radius})"),
            "thisComp.layer(2).effect(@effect.gaussian_blur)(@param.radius)",
        ),
        ("thisLayer.param(\"no such\")".to_owned(), "thisLayer.param(\"no such\")"),
        ("'me@home' + \"Box\" /* \"Box\" */".to_owned(), "'me@@home' + \"Box\" /* \"Box\" */"),
        ("thisComp.layer(\"Box\").rotation +".to_owned(), "thisComp.layer(\"Box\").rotation +"),
    ];
    for (typed, saved) in cases {
        s.write(&at, &typed);
        assert_eq!((s.saved(&at).as_str(), s.seen(&at)), (saved, typed));
    }
}

#[test]
fn renaming_anything_changes_what_he_sees_and_not_the_value() {
    let mut s = Scene::new();
    let at = s.at(s.over, "rotation");
    let (blur, radius) = (quoted("effect.gaussian_blur"), quoted("param.radius"));
    s.write(&at, &format!("comp(\"Main\").layer(\"Box\").effect({blur})({radius})"));
    let (comp, box_, item) = (s.comp, s.box_, s.blur);
    let saved = s.saved(&at);
    s.edit(|e| {
        e.rename(Thing::Comp(comp), "Scene \"1\"")?;
        e.rename(Thing::Layer(box_), "Card")?;
        e.rename(Thing::Item(item), "Soft")
    });
    assert_eq!(s.seen(&at), format!("comp(\"Scene \\\"1\\\"\").layer(\"Card\").effect(\"Soft\")({radius})"));
    assert_eq!((s.saved(&at), s.value(&at, 0)), (saved.clone(), Value::Number(10.0)));
    // Opened in the editor and saved again: nothing changes.
    let seen = s.seen(&at);
    s.write(&at, &seen);
    assert_eq!((s.saved(&at), s.value(&at, 0)), (saved, Value::Number(10.0)));
}

#[test]
fn two_with_the_same_name_are_told_apart() {
    let mut s = Scene::new();
    let (over, box_) = (s.over, s.box_);
    s.edit(|e| e.rename(Thing::Layer(box_), "Same"));
    s.edit(|e| e.rename(Thing::Layer(over), "Same"));
    let (turn, size) = (s.at(over, "rotation"), s.at(box_, "opacity"));
    s.edit(|e| e.change_value(&turn, Frame(0), &Value::Number(33.0), false));
    s.write(&size, "thisComp.layer(\"Same#2\").rotation");
    assert_eq!(
        (s.seen(&size), s.value(&size, 0)),
        ("thisComp.layer(\"Same#2\").rotation".to_owned(), Value::Number(33.0))
    );
    s.edit(|e| e.rename(Thing::Layer(over), "Other"));
    assert_eq!(
        (s.seen(&size), s.value(&size, 0)),
        ("thisComp.layer(\"Other\").rotation".to_owned(), Value::Number(33.0))
    );
}

#[test]
fn pointing_at_a_value_writes_code_that_reads_it() {
    let mut s = Scene::new();
    let (turn, own) = (s.at(s.over, "rotation"), s.at(s.box_, "rotation"));
    let cases = [
        (s.at(s.box_, "scale"), Some(0), "thisComp.layer(\"Box\").transform.scale[0]".to_owned()),
        (s.at(s.over, "scale"), Some(1), "transform.scale[1]".to_owned()),
        (
            s.at(s.box_, "solid_size"),
            Some(1),
            // It has no row, so it is found by its code name.
            "thisComp.layer(\"Box\").param(\"solid_size\")[1]".to_owned(),
        ),
        (
            Address::new(Thing::Item(s.blur), "radius"),
            None,
            format!("thisComp.layer(\"Box\").effect({})({})", quoted("effect.gaussian_blur"), quoted("param.radius")),
        ),
    ];
    for (to, part, wanted) in cases {
        let code = app_expr::address(&s.eval(), &turn, &to, part).unwrap();
        assert_eq!(code, wanted);
        let found = s.try_run(&turn, &code, 0).unwrap();
        assert_eq!(found[0], s.value(&to, 0).numbers()[part.unwrap_or(0)], "{code}");
    }
    let radius = Address::new(Thing::Item(s.blur), "radius");
    let near = app_expr::address(&s.eval(), &own, &radius, None).unwrap();
    assert_eq!(near, format!("effect({})({})", quoted("effect.gaussian_blur"), quoted("param.radius")));
}

/// Every value of every layer and effect can be pointed at, and what is written then has only code names in it.
#[test]
fn every_value_can_be_pointed_at() {
    let mut s = Scene::new();
    let at = s.at(s.over, "rotation");
    let mut all = Vec::new();
    for owner in [Thing::Layer(s.box_), Thing::Item(s.blur)] {
        all.extend(
            s.store.project().rows(owner).iter().map(|spec| (Address::new(owner, &spec.key), spec.choices.clone())),
        );
    }
    for (to, choices) in all {
        let code = app_expr::address(&s.eval(), &at, &to, Some(0));
        if to.param.as_str() == "mask" {
            assert_eq!(code, None, "there is nothing in a mask that code can read");
            continue;
        }
        let code = code.unwrap();
        s.write(&at, &format!("var v = {code}; 1"));
        let saved = s.saved(&at);
        assert!(!saved.contains('"'), "{saved}");
        assert!(s.fault(&at, 0).is_none(), "{code}: {:?}", s.fault(&at, 0));
        assert!(!matches!(choices, Choices::Fixed(list) if list.iter().any(|c| saved.contains(&format!("'{c}'")))));
    }
}

/// The letters animator has two values called the same, of which one shows at a time.
#[test]
fn a_value_that_shares_its_name_stays_the_one_it_was() {
    let mut s = Scene::new();
    let (comp, track, at) = (s.comp, s.tracks[0], s.at(s.box_, "rotation"));
    let span = Span { start: Frame(300), end: Frame(400) };
    let letters = s.edit(|e| {
        let layer = e.add_layer(comp, track, span, LayerKind::Text, Name::own("Title"))?;
        e.add_item(Thing::Layer(layer), Family::Animator, "letters")
    });
    let project = s.store.project();
    let rows: Vec<_> = project.rows(Thing::Item(letters)).iter().map(|r| r.key.to_string()).collect();
    let all = project.specs(Thing::Item(letters));
    let name = |key: &str| text(&format!("param.{key}")).to_owned();
    let hidden =
        all.iter().find(|s| !rows.iter().any(|r| *s.key == **r) && rows.iter().any(|r| name(r) == name(&s.key)));
    let Some(hidden) = hidden.map(|s| s.key.to_string()) else { return };
    let source = format!("thisComp.layer(@0).animator(@1)(@param.{hidden})");
    let layer = s.store.project().holder(letters);
    let code = Expression { source: source.clone(), refs: vec![layer, Some(Thing::Item(letters))], enabled: true };
    s.edit(|e| {
        e.prop(&at)?.expression = Some(code);
        Ok(())
    });
    let seen = s.seen(&at);
    s.write(&at, &format!("{seen} + 1"));
    assert_eq!(s.saved(&at), format!("{source} + 1"));
}

#[test]
fn a_copy_points_at_the_copies_and_a_deleted_one_at_nothing() {
    let mut s = Scene::new();
    let (comp, [low, high], box_, over) = (s.comp, s.tracks, s.box_, s.over);
    let at = s.at(over, "rotation");
    s.write(&at, "thisComp.layer(\"Box\").rotation");
    let by = Frame(300);
    let copies = [CopyTo { layer: box_, track: low, by }, CopyTo { layer: over, track: high, by }];
    let made = s.edit(|e| e.copy_layers(comp, &copies));
    let turned = s.at(made[0], "rotation");
    s.edit(|e| e.change_value(&turned, Frame(0), &Value::Number(12.0), false));
    let copy = s.at(made[1], "rotation");
    assert_eq!([s.value(&copy, 0), s.value(&at, 0)], [Value::Number(12.0), Value::Number(0.0)]);
    s.edit(|e| e.remove(&[Thing::Layer(box_)], Frame(0)));
    assert_eq!(s.fault(&at, 0).unwrap().name(), "gone");
    assert_eq!(s.seen(&at), "thisComp.layer(null).rotation");
    assert_eq!(s.value(&at, 0), Value::Number(0.0));
}

#[test]
fn every_fault_has_a_text() {
    let source = concat!(
        include_str!("../../src/host.rs"),
        include_str!("../../src/engine.rs"),
        include_str!("../../src/parse.rs")
    );
    let words = source.split('"').skip(1).step_by(2).filter(|w| w.starts_with("no_") || w.starts_with("not_"));
    for word in words.chain([
        "circle",
        "too_much",
        "syntax",
        "code",
        "line",
        "engine",
        "too_long",
        "gone",
        "wrong_kind",
        "too_few",
    ]) {
        assert!(app_labels::get(&format!("fault.{word}")).is_some(), "add fault.{word} to labels.txt");
    }
    let fault = Fault::Code { what: "no_layer", detail: "Box".into(), line: Some(2) };
    let shown = app_expr::fault_text(&fault);
    let renamed = std::env::var_os("CREATE_RENAME_TEST").is_some();
    assert!(renamed || shown.contains("Box") && shown.contains('2'), "{shown}");
}
