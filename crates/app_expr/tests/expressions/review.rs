//! What a look at expressions with fresh eyes found (docs/decisions/0009-expressions.md).

use crate::scene::{Scene, near};
use app_project::{Address, Fault, LayerKind, Name, Span, Value};
use app_time::Frame;

/// Goes from 0 to 90 in ten frames, and stops.
fn turning() -> Scene {
    let mut s = Scene::new();
    let at = s.at(s.box_, "rotation");
    s.key(&at, 0, Value::Number(0.0));
    s.key(&at, 10, Value::Number(90.0));
    s
}

#[test]
fn just_before_a_key_the_speed_is_the_speed_into_it() {
    let mut s = turning();
    let speed = |s: &mut Scene, code: &str, frame| s.run("opacity", code, frame)[0];
    let before = speed(&mut s, "thisLayer.rotation.velocityAtTime(thisLayer.rotation.key(2).time - .001) / 10", 20);
    assert!((before - 22.5).abs() < 1e-3, "{before}");
    let on = speed(&mut s, "thisLayer.rotation.velocityAtTime(thisLayer.rotation.key(2).time) / 10", 20);
    assert!((on - 11.25).abs() < 1e-3, "half of each side: {on}");
}

#[test]
fn a_loop_goes_on_as_fast_as_it_came_to_the_last_key() {
    let mut s = turning();
    let on = s.run("rotation", "loopOut('continue')", 20);
    assert!((on[0] - 180.0).abs() < 1e-3, "{on:?}");
    let at = s.at(s.box_, "rotation");
    s.edit(|e| {
        for key in &mut e.prop(&at)?.keys {
            let flat = app_project::Handle { time: 0.33, value: 0.0 };
            (key.before, key.after) = (vec![flat], vec![flat]);
        }
        Ok(())
    });
    let eased = s.run("rotation", "loopOut('continue')", 50);
    assert!((eased[0] - 90.0).abs() < 1e-3, "it had stopped: {eased:?}");
}

#[test]
fn the_second_half_of_a_split_clip_goes_on_wiggling() {
    let mut s = Scene::new();
    let first = s.at(s.box_, "rotation");
    let code = "wiggle(2, 30) + random(5)";
    s.write(&first, code);
    let whole: Vec<_> = (100..110).map(|f| s.value(&first, f)).collect();
    let box_ = s.box_;
    let after = s.edit(|e| e.split_layer(box_, Frame(100)));
    let second = Address::layer(after, "rotation");
    let half = |s: &Scene, at: &Address| (100..110).map(|f| s.value(at, f)).collect::<Vec<_>>();
    assert_eq!(half(&s, &second), whole);
    s.write(&second, &format!("{code} + 0"));
    assert_eq!(half(&s, &second), whole, "also when he writes on it");
    let copy = s.edit(|e| e.split_layer(after, Frame(105)));
    assert_eq!(s.value(&Address::layer(copy, "rotation"), 106), whole[6], "and when it is split again");
    let track = s.tracks[1];
    let comp = s.comp;
    let copies = [app_project::CopyTo { layer: after, track, by: Frame(0) }];
    let own = s.edit(|e| e.copy_layers(comp, &copies))[0];
    assert_ne!(s.value(&Address::layer(own, "rotation"), 101), whole[1], "a copy has its own");
}

#[test]
fn a_chain_that_is_too_long_is_found_out_once() {
    let mut s = Scene::new();
    let comp = s.comp;
    let mut all = Vec::new();
    for i in 0..200 {
        let next = s.edit(|e| {
            let track = e.add_track(comp, None)?;
            let span = Span { start: Frame(0), end: Frame(250) };
            e.add_layer(comp, track, span, LayerKind::Empty, Name::own(&format!("L{i}")))
        });
        let at = s.at(next, "rotation");
        let before = if i == 0 { "Box".to_owned() } else { format!("L{}", i - 1) };
        s.write(&at, &format!("thisComp.layer(\"{before}\").rotation + 1"));
        all.push(at);
    }
    let eval = s.eval();
    let began = std::time::Instant::now();
    let shown: Vec<_> = all.iter().rev().map(|at| eval.on_frame(at, Frame(3))).collect();
    assert!(began.elapsed().as_secs() < 20, "{:?}", began.elapsed());
    let moment = app_project::Moment::new(comp, Frame(3));
    assert_eq!(eval.fault(all.last().unwrap(), moment), Some(Fault::TooMuch));
    assert_eq!(eval.fault(&all[100], moment), None);
    assert_eq!(shown[199 - 100], Some(Value::Number(101.0)));
    // Asked for in the other order it is all the same.
    let eval = s.eval();
    let other: Vec<_> = all.iter().map(|at| eval.on_frame(at, Frame(3))).collect();
    assert!(other.iter().eq(shown.iter().rev()));
}

#[test]
fn code_says_which_comp_a_layer_is_in_when_it_is_another_one() {
    let mut s = Scene::new();
    let at = s.at(s.over, "position");
    s.write(&at, "thisComp.layer(\"Box\").position");
    let box_ = s.box_;
    s.edit(|e| e.nest_layers(&[box_], Name::own("Inner"), Frame(0)));
    let seen = s.seen(&at);
    assert_eq!(seen, "comp(\"Inner\").layer(\"Box\").position");
    let before = s.value(&at, 0);
    s.write(&at, &format!("{seen} + [1, 0]"));
    assert_eq!(s.fault(&at, 0), None);
    let (Value::Pair(a), Value::Pair(b)) = (before, s.value(&at, 0)) else { panic!() };
    assert!(near(&[a[0] + 1.0, a[1]], &b));
}

#[test]
fn a_word_that_is_not_there_is_named() {
    let mut s = Scene::new();
    let mut says = |code: &str| {
        let at = s.at(s.box_, "rotation");
        s.write(&at, code);
        app_expr::fault_text(&s.fault(&at, 25).expect(code))
    };
    let said = |word: &str| app_labels::text("fault.no_value").replace("{}", word);
    assert_eq!(says("thisLayer.positon"), said("positon"));
    assert_eq!(says("thisComp.layer(\"Over\").rotaton + 5"), said("rotaton"));
    assert_eq!(says("thisComp.layer(1).toComp([0, 0])"), said("toComp"));
    assert_eq!(says("thisLayer.position.valueAtTme(1)"), said("valueAtTme"));
    assert_eq!(says("1 +"), app_labels::text("fault.unfinished"));
    assert_eq!(says("1 + )"), app_labels::text("fault.unexpected").replace("{}", ")"));
    assert_eq!(says("wiggle(1, 2"), app_labels::text("fault.missing").replace("{}", ")"));
    let mut s = Scene::new();
    assert_eq!(s.run("position", "[value[0], value[1], value[2]]", 0).len(), 2, "code for three dimensions");
}

#[test]
fn large_numbers_are_written_with_commas() {
    let mut s = Scene::new();
    let mut is = |code: &str, wanted: &str| {
        assert_eq!(s.run("rotation", &format!("{code} === \"{wanted}\" ? 1 : 0"), 0), [1.0], "{code}");
    };
    is("(1234567).toLocaleString()", "1,234,567");
    is("(-1234.5678).toLocaleString()", "-1,234.568");
    is("(999).toLocaleString()", "999");
    is("(1234.5).toLocaleString('en-US', { style: 'currency', currency: 'USD' })", "$1,234.50");
    is("(0.256).toLocaleString('en-US', { style: 'percent' })", "26%");
}

#[test]
fn the_start_of_the_source_stays_when_the_clip_is_cut() {
    let mut s = Scene::new();
    let box_ = s.box_;
    s.edit(|e| e.trim_start(box_, Frame(50)));
    assert!(near(&s.run("rotation", "[inPoint, startTime][0]", 60), &[2.0]));
    assert!(near(&s.run("rotation", "startTime", 60), &[0.0]));
}

#[test]
fn nothing_of_the_engine_is_there_that_was_not_weighed() {
    let mut s = Scene::new();
    let gone = "Date Proxy ArrayBuffer Uint8Array DataView Atomics SharedArrayBuffer performance atob WeakRef BigInt \
                Function eval Promise queueMicrotask Iterator DOMException navigator gc";
    for word in gone.split_whitespace() {
        assert_eq!(s.run("rotation", &format!("typeof {word} === 'undefined' ? 1 : 0"), 0), [1.0], "{word}");
    }
}

#[test]
fn numbers_in_code_are_found_and_changed() {
    let code = "// é 9\nvar speed = 2;\namount = -30.5; a = 1; a = a + 0x10;\nwiggle(speed, amount) + position[0] - 4\n[1, 'x 7', 1e3]";
    let all = app_expr::numbers(code);
    let seen: Vec<_> = all.iter().map(|n| (n.name.as_deref(), n.value, n.decimals, n.is_place)).collect();
    let plain = |v, place| (None, v, 0, place);
    let named = [(Some("speed"), 2.0, 0, false), (Some("amount"), -30.5, 1, false)];
    assert_eq!(seen[..2], named);
    assert_eq!(seen[2..], [plain(1.0, false), plain(0.0, true), plain(4.0, false), plain(1.0, false)]);
    let with = |i: usize, to: &str| app_expr::with_number(code, &all[i], to);
    assert_eq!(with(1, "7"), code.replace("-30.5", "7"));
    assert_eq!(with(0, "-2"), code.replace("speed = 2", "speed = -2"));
    assert_eq!(with(4, "-3"), code.replace("- 4", "- (-3)"));
    assert!(app_expr::numbers("1 +").is_empty());
}

#[test]
fn a_value_follows_only_the_number_it_was_pulled_to() {
    let mut s = Scene::new();
    let (at, to) = (s.at(s.over, "position"), s.at(s.box_, "position"));
    let (turn, own) = (s.at(s.over, "rotation"), s.value(&at, 0));
    let mut follow = |at: &Address, to: &Address, part| {
        let code = app_expr::following(&s.eval(), at, to, part).unwrap();
        s.write(at, &code);
        assert_eq!(s.fault(at, 0), None, "{code}");
        let made = s.value(at, 0).numbers().to_vec();
        s.write(at, "");
        made
    };
    let there = follow(&at, &to, None);
    assert_eq!(follow(&at, &to, Some(0)), [there[0], own.numbers()[1]]);
    assert_eq!(follow(&at, &to, Some(1)), [own.numbers()[0], there[1]]);
    assert_eq!(follow(&turn, &to, Some(1)), [there[1]]);
    assert_eq!(follow(&turn, &to, None), [there[0]]);
    assert_eq!(follow(&at, &turn, None), [0.0, 0.0]);
}
