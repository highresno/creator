//! What the code can say, from what the prototype does (its tests/wexpr.js) and from After Effects.

use crate::scene::{Scene, near, quoted};
use app_project::{Family, LayerKind, Name, Span, Thing, Value};
use app_time::{Fps, Frame};

#[test]
fn it_counts_with_numbers_and_lists() {
    let mut s = Scene::new();
    let cases: &[(&str, &str, &[f64])] = &[
        ("rotation", "time*50", &[50.0]),
        ("rotation", "frame", &[25.0]),
        ("position", "value+[10,-5]", &[970.0, 535.0]),
        ("position", "value*2", &[1920.0, 1080.0]),
        ("position", "-position", &[-960.0, -540.0]),
        ("position", "[100, 200] / 2 - 10", &[40.0, 90.0]),
        ("position", "[1, 2, 3]", &[1.0, 2.0]),
        ("position", "7", &[7.0, 7.0]),
        ("position", "[position[0], opacity]", &[960.0, 100.0]),
        ("position", "position.map(x => x / 2)", &[480.0, 270.0]),
        ("position", "var [x, y] = position; [y, x]", &[540.0, 960.0]),
        ("position", "add(position, [1, 1])", &[961.0, 541.0]),
        ("position", "normalize([3, 4])", &[0.6, 0.8]),
        ("position", "var p = position.value; p[0] += 5; p[1] *= 2; p", &[965.0, 1080.0]),
        ("position", "var x = time * 10\n[x, 0]", &[10.0, 0.0]),
        ("rotation", "length([3, 4])", &[5.0]),
        ("rotation", "length([1, 1], [4, 5])", &[5.0]),
        ("rotation", "dot([1, 2], [3, 4])", &[11.0]),
        ("rotation", "clamp(50, 0, 10)", &[10.0]),
        ("rotation", "linear(time, 0, 2, 0, 100)", &[50.0]),
        ("rotation", "ease(0.25, 0, 100)", &[15.625]),
        ("rotation", "easeIn(0.5, 0, 100)", &[25.0]),
        ("rotation", "easeOut(0.5, 0, 100)", &[75.0]),
        ("position", "linear(0.5, [0, 10], [10, 20])", &[5.0, 15.0]),
        ("rotation", "Math.round(Math.sin(degreesToRadians(90)) * 10)", &[10.0]),
        ("rotation", "timeToFrames(2) + framesToTime(50)", &[52.0]),
        ("rotation", "posterizeTime(2); time", &[1.0]),
        ("rotation", "10 % 4 + 2 ** 3", &[10.0]),
        ("rotation", "true", &[1.0]),
        ("solid_color", "hexToRgb('#ff0000')", &[1.0, 0.0, 0.0, 1.0]),
        ("solid_color", "hslToRgb([1/3, 1, 0.5])", &[0.0, 1.0, 0.0, 1.0]),
        ("solid_color", "rgbToHsl([0, 0, 1])", &[2.0 / 3.0, 1.0, 0.5, 1.0]),
        ("solid_color", "0.5", &[0.5, 0.5, 0.5, 1.0]),
    ];
    for (param, code, wanted) in cases {
        let found = s.run(param, code, 25);
        assert!(near(&found, wanted), "{code}: {found:?}");
    }
}

#[test]
fn it_is_real_javascript() {
    let mut s = Scene::new();
    let cases = [
        ("if (time > 0) { 1 } else { 2 }", 1.0),
        ("if (rotation) 1; else 2", 2.0),
        ("if (rotation === 0) 1; else 2", 1.0),
        ("rotation || 5", 5.0),
        ("!rotation ? 3 : 4", 3.0),
        ("function f(x) { return x * 2 } f(4)", 8.0),
        ("return 5", 5.0),
        ("x = 3; x + 1", 4.0),
        ("value = value + 7; value", 7.0),
        ("var s = 0; for (var i = 0; i < 10; i++) s += i; s", 45.0),
        ("let n = 0; for (const x of [1, 2, 3]) { n += x } n", 6.0),
        ("let n = 0; do n++; while (n < 5); n", 5.0),
        ("switch (rotation) { case 0: 11; break; default: 12 }", 11.0),
        ("const {a, b = 2} = {a: 1}; a + b", 3.0),
        ("const o = {time, frame}; o.time + o.frame", 26.0),
        ("const o = {n: 1}; o.n += 2; o['n'] *= 5; o.n", 15.0),
        ("const l = [1, 2]; let i = 0; l[i++] += 5; l[0] * 10 + i", 61.0),
        ("class A { constructor(x) { this.x = x } get two() { return this.x * 2 } } new A(4).two", 8.0),
        ("try { nothing.here } catch (e) { 9 }", 9.0),
        ("typeof nothing === 'undefined' ? 1 : 2", 1.0),
        ("parseInt('a12b'.replace(/\\D/g, ''))", 12.0),
        ("`${rotation}5` * 1", 5.0),
        ("[3, 1, 2].sort()[0]", 1.0),
        ("JSON.stringify({a: 1, b: [2, 3]}).length", 17.0),
        ("JSON.stringify({a: 1, b: [2, 3]}, ['b']).length", 11.0),
        ("JSON.parse('[1, 2]')[1]", 2.0),
        ("Math.max(...[1, 5, 3])", 5.0),
        ("function* g() { yield 1; yield 2 } [...g()].length", 2.0),
        ("new Map([['a', 4]]).get('a')", 4.0),
        ("1 + /* two\nlines */ 2 // three", 3.0),
        ("(2 + 3) * -(1 - 2)", 5.0),
        ("-2 * (3 - 1) ** 2", -8.0),
        ("1 - 2 - 3", -4.0),
    ];
    for (code, wanted) in cases {
        let found = s.run("rotation", code, 25);
        assert!(near(&found, &[wanted]), "{code}: {found:?}");
    }
}

#[test]
fn it_reads_other_layers_effects_and_keys() {
    let mut s = Scene::new();
    let (turn, over) = (s.at(s.box_, "rotation"), s.at(s.over, "rotation"));
    s.write(&turn, "time*50");
    let (blur, radius) = (quoted("effect.gaussian_blur"), quoted("param.radius"));
    let cases = [
        ("thisComp.layer(\"Box\").transform.rotation/2".to_owned(), 25.0),
        ("thisComp.layer(\"Box\").rotation.valueAtTime(time-.5)".to_owned(), 25.0),
        ("thisComp.layer(\"Box\").rotation.velocity".to_owned(), 50.0),
        ("thisComp.layer(\"box\").position[0]".to_owned(), 960.0),
        ("thisComp.layer(2).rotation".to_owned(), 50.0),
        ("thisComp.layer(thisLayer, 1).rotation".to_owned(), 50.0),
        ("comp(\"Main\").layer(\"Box\").rotation".to_owned(), 50.0),
        (format!("thisComp.layer(\"Box\").effect({blur})({radius})"), 10.0),
        (format!("thisComp.layer(\"Box\").effect({blur}).param({radius})"), 10.0),
        (format!("var b = thisComp.layer(\"Box\"); b.effect({blur})({radius})"), 10.0),
        (format!("thisComp.layer(2).effect({blur})({radius})"), 10.0),
        ("thisComp.layer(\"Box\").effect(1)(1)".to_owned(), 10.0),
        ("thisComp.layer(\"Box\").param(\"solid_size\")[0]".to_owned(), 1920.0),
        ("index * 100 + thisComp.numLayers".to_owned(), 102.0),
        ("thisComp.layer(\"Box\").index".to_owned(), 2.0),
        ("width + thisComp.height + outPoint + thisComp.duration".to_owned(), 3020.0),
        ("name === 'Over' && thisComp.name === 'Main' ? 1 : 0".to_owned(), 1.0),
        ("hasParent ? 1 : 0".to_owned(), 0.0),
        ("var i = 'Bo'; thisComp.layer(i + 'x').rotation".to_owned(), 50.0),
    ];
    for (code, wanted) in cases {
        let found = s.try_run(&over, &code, 25);
        assert!(found.as_ref().is_ok_and(|f| near(f, &[wanted])), "{code}: {found:?} {:?}", s.fault(&over, 25));
    }
    let (over_id, box_) = (s.over, s.box_);
    s.edit(|e| e.set_parent(over_id, Some(box_), Frame(25)));
    assert_eq!(s.try_run(&over, "parent.rotation", 25), Ok(vec![50.0]));
}

#[test]
fn it_loops_and_reads_keys() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "rotation");
    s.key(&at, 0, Value::Number(0.0));
    s.key(&at, 10, Value::Number(90.0));
    let cases = [
        ("loopOut()", 12, 18.0),
        ("loopOut(\"pingpong\")", 12, 72.0),
        ("loopOut(\"offset\")", 12, 108.0),
        ("loopOut(\"continue\")", 12, 108.0),
        ("loopOutDuration('cycle', 0.2)", 12, 63.0),
        ("loopIn()", -2, 72.0),
        ("loopIn('pingpong')", -2, 18.0),
        ("loopIn('offset')", -2, -18.0),
        ("loopIn('continue')", -2, -18.0),
        ("value", 5, 45.0),
        ("valueAtTime(0)", 5, 0.0),
        ("velocity", 5, 225.0),
        ("speedAtTime(0.2)", 0, 225.0),
        ("numKeys", 5, 2.0),
        ("key(2).value", 5, 90.0),
        ("key(2).time", 5, 0.4),
        ("nearestKey(0.3).index", 5, 2.0),
        ("thisProperty.key(1).index", 5, 1.0),
    ];
    for (code, frame, wanted) in cases {
        let found = s.run("rotation", code, frame);
        assert!((found[0] - wanted).abs() < 1e-4, "{code} at {frame}: {found:?}");
    }
    assert_eq!(s.wrong("key(3)"), "no_key");
    assert_eq!(s.wrong("loopOut('round')"), "no_loop");
}

#[test]
fn chance_is_the_same_every_time_and_moves() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "position");
    for code in ["wiggle(2,30)", "value + random([-30, -30], [30, 30])", "value + [noise(time), noise(time + 9)] * 30"]
    {
        s.write(&at, code);
        let all: Vec<_> = (0..100).map(|f| s.value(&at, f).pair().unwrap()).collect();
        let again: Vec<_> = (0..100).rev().map(|f| s.value(&at, f).pair().unwrap()).collect();
        assert!(all.iter().eq(again.iter().rev()), "{code}");
        let x = |f: fn(f64, f64) -> f64, start| all.iter().map(|p| p[0] - 960.0).fold(start, f);
        assert!(x(f64::min, 0.0) >= -30.0 && x(f64::max, 0.0) <= 30.0, "{code}");
        assert!(x(f64::max, -99.0) - x(f64::min, 99.0) > 20.0, "{code}");
        assert!(all.iter().any(|p| ((p[0] - 960.0) - (p[1] - 540.0)).abs() > 0.01), "{code}");
    }
    s.write(&at, "seedRandom(3, true); random()");
    assert_eq!(s.value(&at, 1), s.value(&at, 90));
    // As in the prototype: the same numbers, so the same movement.
    assert_ne!(s.run("rotation", "seedRandom(1); random()", 5), s.run("rotation", "seedRandom(2); random()", 5));
}

#[test]
fn every_kind_of_value_can_have_one() {
    let mut s = Scene::new();
    let (comp, track) = (s.comp, s.tracks[0]);
    let span = Span { start: Frame(300), end: Frame(400) };
    let title = s.edit(|e| e.add_layer(comp, track, span, LayerKind::Text, Name::Source));
    let text = s.at(title, "text");
    s.write(&text, "'Frame ' + frame");
    let Value::StyledText(styled) = s.value(&text, 7) else { panic!("not text") };
    assert_eq!(styled.text, "Frame 7");
    let turn = s.at(s.box_, "rotation");
    s.write(&text, "42");
    s.write(&turn, "thisComp.layer(2).text.sourceText.length");
    assert_eq!(s.fault(&turn, 0), None);
    assert_eq!(s.value(&turn, 0), Value::Number(2.0));
    let blend = s.at(s.box_, "blend");
    s.write(&blend, "time > 1 ? 'add' : 'normal'");
    assert_eq!([s.value(&blend, 0), s.value(&blend, 50)], [Value::choice("normal"), Value::choice("add")]);
    s.write(&blend, "'no such mode'");
    assert_eq!(s.fault(&blend, 0).unwrap().name(), "wrong_kind");
    let linked = s.at(s.box_, "scale_linked");
    s.write(&linked, "false");
    assert_eq!(s.value(&linked, 0), Value::Bool(false));
    // The value keeps to its own range.
    assert_eq!(s.run("opacity", "500", 0), [100.0]);
}

#[test]
fn another_comp_with_another_rate_is_read_at_the_same_moment() {
    let mut s = Scene::new();
    let far = s.edit(|e| {
        let comp = e.add_comp(Name::own("Far"), [100, 100], Fps::new(50, 1).unwrap(), Frame(500));
        let track = e.comp(comp)?.tracks[0].id;
        e.add_layer(comp, track, Span { start: Frame(0), end: Frame(500) }, LayerKind::Solid, Name::own("Dot"))
    });
    let at = s.at(far, "rotation");
    s.write(&at, "frame");
    assert_eq!(s.run("rotation", "comp('Far').layer('Dot').rotation", 25), [50.0]);
}

#[test]
fn shapes_can_be_read() {
    let mut s = Scene::new();
    let (comp, track) = (s.comp, s.tracks[0]);
    let span = Span { start: Frame(300), end: Frame(400) };
    s.edit(|e| {
        let layer = e.add_layer(comp, track, span, LayerKind::Vector, Name::own("Art"))?;
        e.add_item(Thing::Layer(layer), Family::Shape, "outline")
    });
    let (shape, width) = (quoted("shape.outline"), quoted("param.stroke_width"));
    let code = format!("thisComp.layer('Art').shape({shape})({width})");
    assert_eq!(s.run("rotation", &code, 0), [10.0]);
}

/// A value he keeps in a variable can be changed there, as a list. The value itself is not.
#[test]
fn a_part_can_be_changed_in_a_copy() {
    let mut s = Scene::new();
    let cases = [
        ("var p = position; p[0] = 5; p", [5.0, 540.0]),
        ("var p = position; p[0] += 5; p", [965.0, 540.0]),
        ("value[1] = 3; value", [960.0, 3.0]),
        ("var p = position; p[0] = 5; position", [960.0, 540.0]),
    ];
    for (code, wanted) in cases {
        assert_eq!(s.run("position", code, 0), wanted, "{code}");
    }
    assert_eq!(s.wrong("thisLayer.width = 5; 1"), "code");
}

#[test]
fn objects_of_his_own_work_as_in_any_javascript() {
    let mut s = Scene::new();
    let cases = [
        ("var o = {}; o.valueOf = () => 7; o * 1", 7.0),
        ("function V(x) { this.x = x } V.prototype.valueOf = function () { return this.x }; new V(3) * 2", 6.0),
        ("var o = {}; o.toString = () => 'abc'; String(o).length", 3.0),
        ("const e = new Error('a'); e.name = 'B'; e.name === 'B' ? 1 : 0", 1.0),
        ("(function () { return Array.prototype.slice.call(arguments, 1).length })(1, 2, 3)", 2.0),
        ("[3, 20, 100].sort()[0]", 100.0),
        ("[[1, [2]], 3].flat().length", 3.0),
        ("[1, 2].flatMap(x => [x, x]).length", 4.0),
        ("Array.from(new Set([1, 1, 2]), x => x * 2)[1]", 4.0),
        ("[1].concat([2, 3], 4).length", 4.0),
        ("Math.max(...[1, 9, 3])", 9.0),
    ];
    for (code, wanted) in cases {
        assert_eq!(s.run("rotation", code, 0), [wanted], "{code}");
    }
}

#[test]
fn more_after_effects_words() {
    let mut s = Scene::new();
    let cases = [
        ("framesToTime(50, 50)", 1.0),
        ("timeToFrames(2, 10)", 20.0),
        ("cross([1, 0, 0], [0, 1, 0])[2]", 1.0),
        ("linear(0.5, 0, [10, 20])[1]", 10.0),
        ("thisComp.layer(\"Over\").active ? 1 : 0", 1.0),
        ("posterizeTime(2); time = time + 0; time", 1.0),
    ];
    for (code, wanted) in cases {
        assert_eq!(s.run("rotation", code, 30), [wanted], "{code}");
    }
    let at = s.at(s.over, "rotation");
    for (frame, value) in [(0, 0.0), (50, 100.0), (100, 0.0)] {
        s.key(&at, frame, Value::Number(value));
    }
    let over = "thisComp.layer(\"Over\").rotation";
    assert_eq!(s.run("rotation", &format!("{over}.key(2)[0]"), 0), [100.0]);
    assert!(near(&s.run("rotation", &format!("{over}.smooth(0.4, 5)"), 25), &[50.0]));
    let still = s.run("rotation", &format!("{over}.temporalWiggle(1, 0)"), 25);
    assert_eq!(still, [50.0]);
    assert_ne!(s.run("rotation", &format!("{over}.temporalWiggle(3, 0.5)"), 27), [54.0]);
    let high = s.tracks[1];
    s.edit(|e| {
        e.track(high)?.muted = true;
        Ok(())
    });
    assert_eq!(s.run("rotation", "thisComp.layer(\"Over\").active ? 1 : 0", 30), [0.0]);
}
