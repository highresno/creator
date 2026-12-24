//! An expression can not hang the app, crash it, get out of it, or give another picture the second time.

use crate::scene::Scene;
use app_expr::Scripts;
use app_project::{Address, Eval, Value};
use app_time::Frame;
use std::time::{Duration, Instant};

/// Far above what they take, for a slow machine that does other things too.
const SOON: Duration = Duration::from_secs(4);

#[test]
fn code_that_never_ends_is_stopped() {
    let mut s = Scene::new();
    let cases = [
        "while(true){}",
        "for(;;);",
        "do {} while (1)",
        "function f(){ f() } f()",
        "const f = () => f(); f()",
        "while(true){ try { while(true){} } catch(e) {} }",
        "while(true){ try { while(true){} } finally { continue } }",
        "try { while(true){} } catch(e) {} 5",
        "function* g(){ while(true) yield 1 } [...g()]",
        "[1,2,3].sort(() => { while(true){} })",
        "const l = []; while(true) l.push(l)",
        "let t = 'x'; while(true) t += t",
        "let t = 'x'.repeat(1e6); let n = 0; while(true) n += t.indexOf('y')",
        "let l = Array(100000).fill(1); while(true) l = [...l]",
        "Array(4e9).indexOf(1)",
        "Array.prototype.indexOf.call({length: 1e15}, 1)",
        "Array.from({length: 1e15}, () => 1)",
        "Array(4e9).join()",
        "/^(a+)+$/.test('a'.repeat(40) + 'b')",
        "while(true) thisComp.layer(\"Over\").rotation.valueAtTime(Math.random())",
        "const o = {get a() { return this.a }}; o.a",
        "const o = {toString() { return '' + this }}; '' + o",
        "JSON.stringify({toJSON() { return this.toJSON() }})",
        "class A { static x = new A() }; new A(new A())",
        "let a = []; for (let i = 0; i < 40; i++) a = [a, a]; a.flat(Infinity).length",
        "let a = []; for (let i = 0; i < 40; i++) a = [a, a]; String(a).length",
        "let a = []; for (let i = 0; i < 40; i++) a = [a, a]; JSON.stringify(a).length",
        "Array(4e9).values().next()",
        "new Set(Array(4e9)).size",
        "new Set(Array(4e9)[Symbol.iterator]()).size",
        "new Map(Array(4e9)).size",
        "let k = 0; const o = {get length(){ return k++ ? 1e15 : 1 }}; while(true) Array.prototype.indexOf.call(o, 1)",
        "[].concat({length: 1e15, [Symbol.isConcatSpreadable]: true}); while(true);",
        "String.raw({raw: {length: 1e15}})",
        "const a = 'a'.repeat(9e4); const l = Array(1e5).fill(a + 'b'); l[5] = a + 'c'; while(true) l.sort()",
        "while(true) 'a'.repeat(9e4).indexOf('a'.repeat(4e4) + 'b')",
        "const l = Array(300000).fill(1); while(true) JSON.stringify(l)",
        "const a = 'x'.repeat(9e4), b = 'x'.repeat(9e4); while(true) a === b",
        "const a = 'x'.repeat(9e4); while(true) `${a}`",
        "while(true) try { JSON.stringify(Array(900000).fill('abcdefghijklmnopqrstuvw')) } catch {}",
    ];
    for code in cases {
        let began = Instant::now();
        let name = s.wrong(code);
        let took = began.elapsed();
        assert!(took < SOON, "{code}: {took:?}");

        assert!(["too_much", "code", "not_a_number"].contains(&name.as_str()), "{code}: {name}");
    }
    // And the same thread goes on as if nothing had happened.
    assert_eq!(s.run("rotation", "time * 2", 25), [2.0]);
}

/// Each is fine by itself; together they would take years.
#[test]
fn many_that_ask_each_other_many_times_are_stopped() {
    let mut s = Scene::new();
    let (comp, track, box_) = (s.comp, s.tracks[0], s.box_);
    let mut all = vec![s.at(box_, "rotation")];
    for i in 1..8_i64 {
        let copy = app_project::CopyTo { layer: box_, track, by: Frame(300 * i) };
        let made = s.edit(|e| e.copy_layers(comp, &[copy]))[0];
        all.push(s.at(made, "rotation"));
    }
    for i in 1..all.len() {
        s.edit(|e| e.rename(all[i].owner, &format!("L{i}")));
        let code = format!(
            "let n = 0; for (let i = 0; i < 100; i++) n += thisComp.layer('L{i}').rotation.valueAtTime(time * 0.99 + i / 977); n"
        );
        let from = all[i - 1].clone();
        s.write(&from, &code);
    }
    let began = Instant::now();
    assert_eq!(s.fault(&all[0], 25).unwrap().name(), "too_much");
    assert_eq!(s.value(&all[0], 25), Value::Number(0.0));
    assert!(began.elapsed() < SOON, "{:?}", began.elapsed());
    // The last ones are not to blame.
    assert_eq!(s.fault(&all[6], 25), None);
}

#[test]
fn code_that_is_deep_long_or_odd_does_not_crash() {
    let mut s = Scene::new();
    let n = 9000;
    let deep = [
        format!("{}1{}", "(".repeat(n), ")".repeat(n)),
        format!("{}1{}", "[".repeat(n), "]".repeat(n)),
        format!("{}1", "!".repeat(n)),
        format!("{}1", "- ".repeat(n)),
        format!("1{}", "+1".repeat(n)),
        format!("1{}", "?1:1".repeat(n / 3)),
        "{".repeat(n),
        format!("x{}", ".a".repeat(n)),
        format!("f{}", "()".repeat(n)),
        "x=>".repeat(n / 2),
        format!("`{}", "${`".repeat(n / 2)),
        "a\n(b)".repeat(n / 5),
        "x".repeat(50_000),
        "\u{0}\u{1}\u{2}7\u{3}0".to_owned(),
        "'\\u00020'".to_owned(),
        "@0 @param @@ @".to_owned(),
        "\u{1f600}".to_owned(),
        "throw null".to_owned(),
        "throw '\\u00030'".to_owned(),
        "throw {get message() { throw 1 }, get stack() { throw 2 }}".to_owned(),
        "const e = new Error(); Object.defineProperty(e, 'message', {get() { while(true){} }}); throw e".to_owned(),
        "({valueOf() { while(true){} }}) * 1".to_owned(),
    ];
    let at = s.at(s.box_, "rotation");
    for code in &deep {
        let began = Instant::now();
        let _ = s.try_run(&at, code, 0);
        assert!(began.elapsed() < SOON, "{:?}: {}", began.elapsed(), code.chars().take(30).collect::<String>());
    }
    assert_eq!(s.run("rotation", "time * 2", 25), [2.0]);
}

/// A small stack, as Windows gives the main thread, and a long chain of expressions that each need an engine.
#[test]
fn a_long_chain_works_on_a_small_stack() {
    let small = std::thread::Builder::new().stack_size(1024 * 1024);
    let done = small.spawn(|| {
        let mut s = Scene::new();
        let (comp, track, box_) = (s.comp, s.tracks[0], s.box_);
        let copy = |i: i64| app_project::CopyTo { layer: box_, track, by: Frame(300 * i) };
        let made = s.edit(|e| e.copy_layers(comp, &(1..100_i64).map(copy).collect::<Vec<_>>()));
        s.edit(|e| {
            let mut last = box_;
            for (i, layer) in made.iter().enumerate() {
                e.rename(app_project::Thing::Layer(last), &format!("L{i}"))?;
                app_expr::set(
                    e,
                    &Address::layer(*layer, "rotation"),
                    &format!("thisComp.layer('L{i}').rotation + 1"),
                    None,
                )?;
                last = *layer;
            }
            Ok(())
        });
        s.value(&s.at(made[98], "rotation"), 0)
    });
    assert_eq!(done.unwrap().join().unwrap(), Value::Number(99.0));
}

#[test]
fn there_is_no_way_out() {
    let mut s = Scene::new();
    for word in [
        "Date",
        "Promise",
        "Proxy",
        "BigInt",
        "Iterator",
        "eval",
        "Function",
        "require",
        "process",
        "fetch",
        "WeakRef",
        "performance",
        "h",
        "[].values().map",
        "globalThis.eval",
    ] {
        assert_eq!(s.run("rotation", &format!("typeof {word} === 'undefined' ? 1 : 0"), 0), [1.0], "{word}");
    }
    for code in ["async () => 1", "import('x')", "10n ** 10n", "with (Math) { PI }"] {
        assert_eq!(s.wrong(code), "not_allowed", "{code}");
    }
    for made in ["(function(){})", "(() => 1)", "(function*(){})", "Math.sin", "wiggle"] {
        assert_eq!(
            s.run("rotation", &format!("{made}.constructor === Object || {made}.constructor === undefined ? 1 : 0"), 0),
            [1.0]
        );
    }
}

/// Nothing one run leaves behind can be found by the next.
#[test]
fn a_run_can_not_leave_anything_behind() {
    let mut s = Scene::new();
    let marks = [
        "count = typeof count === 'undefined' ? 1 : count + 1; count",
        "globalThis.count = (globalThis.count || 0) + 1; globalThis.count || 1",
        "Math.count = (Math.count || 0) + 1; Math.count || 1",
        "Array.prototype.count = (Array.prototype.count || 0) + 1; [].count || 1",
        "wiggle.count = (wiggle.count || 0) + 1; wiggle.count || 1",
        "(function(){ return this })().count = ((function(){ return this })().count || 0) + 1; globalThis.count || 1",
        "Object.getPrototypeOf(function*(){}).count = (Object.getPrototypeOf(function*(){}).count || 0) + 1; Object.getPrototypeOf(function*(){}).count || 1",
        "const p = Object.getPrototypeOf(position); p.count = (p.count || 0) + 1; p.count || 1",
        "const p = Object.getPrototypeOf([][Symbol.iterator]()); p.count = (p.count || 0) + 1; p.count || 1",
        "const p = Object.getPrototypeOf(thisLayer); p.count = (p.count || 0) + 1; p.count || 1",
        "seedRandom(5); 1",
        "$$t.n = ($$t.n || 0) + 1; $$t.n",
        "$$put.n = ($$put.n || 0) + 1; $$put.n",
        "position.constructor.n = 1; 1",
        "Object.prototype.toString = () => 'x'; 1",
    ];
    for code in marks {
        let at = s.at(s.box_, "rotation");
        s.write(&at, code);
        // It works, or it is told that this can not be changed; never one the first time and the other the next.
        let first = (s.value(&at, 0), s.fault(&at, 0));
        assert!(first.0 == Value::Number(1.0) || first.1.is_some(), "{code}: {first:?}");
        for _ in 0..2 {
            assert_eq!((s.value(&at, 0), s.fault(&at, 0)), first, "{code}");
        }
    }
}

#[test]
fn a_circle_gives_the_same_whatever_is_asked_for_first() {
    let mut s = Scene::new();
    let (a, b, c) = (s.at(s.box_, "rotation"), s.at(s.over, "rotation"), s.at(s.over, "opacity"));
    s.edit(|e| e.change_value(&a, Frame(0), &Value::Number(1.0), false));
    s.edit(|e| e.change_value(&b, Frame(0), &Value::Number(2.0), false));
    let codes = [
        ("thisComp.layer('Over').rotation + 10", "thisComp.layer('Box').rotation + 10", "rotation"),
        (
            "try { thisComp.layer('Over').rotation } catch(e) { 5 }",
            "thisComp.layer('Box').rotation",
            "try { rotation } catch(e) { 7 }",
        ),
        (
            "thisComp.layer('Over').rotation.valueAtTime(time - 0.04)",
            "thisComp.layer('Box').rotation.valueAtTime(time + 0.04)",
            "rotation",
        ),
        (
            "thisComp.layer('Over').rotation.valueAtTime(time - 0.04)",
            "thisComp.layer('Box').rotation.valueAtTime(time - 0.04)",
            "rotation",
        ),
        // Goes back in time to a start: no circle.
        (
            "time > 0 ? thisComp.layer('Over').rotation.valueAtTime(time - 0.04) : 3",
            "thisComp.layer('Box').rotation",
            "rotation",
        ),
        ("nothing", "thisComp.layer('Box').rotation", "rotation"),
        ("while(1){}", "try { thisComp.layer('Box').rotation } catch(e) { 6 }", "rotation"),
    ];
    for (on_a, on_b, on_c) in codes {
        s.write(&a, on_a);
        s.write(&b, on_b);
        s.write(&c, on_c);
        let all = [&a, &b, &c];
        let ask = |order: [usize; 3]| {
            let eval = Eval::new(s.store.project()).with_expressions(&Scripts);
            let mut out = [None, None, None];
            for i in order {
                let moment = app_project::Moment::new(s.comp, Frame(4));
                out[i] = Some((eval.value(all[i], moment), eval.fault(all[i], moment)));
            }
            out
        };
        let first = ask([0, 1, 2]);
        for order in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            assert_eq!(ask(order), first, "{on_a} | {on_b} | {on_c} asked {order:?}");
        }
    }
    // The last but two has no circle: 4 frames back to the start.
    s.write(&a, "time > 0 ? thisComp.layer('Over').rotation.valueAtTime(time - 0.04) : 3");
    s.write(&b, "thisComp.layer('Box').rotation");
    assert_eq!((s.fault(&b, 4), s.value(&b, 4)), (None, Value::Number(3.0)));
}

#[test]
fn threads_do_not_wait_and_agree() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "position");
    s.write(&at, "wiggle(3, 50, 4)");
    let project = s.store.project();
    let work =
        |_| (0..200).map(|f| Eval::new(project).with_expressions(&Scripts).on_frame(&at, Frame(f))).collect::<Vec<_>>();
    let all: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..6).map(|i| scope.spawn(move || work(i))).collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(all.iter().all(|a| *a == all[0]));
}

/// One expression can not take the room or the time of the others, now or on a later frame.
#[test]
fn a_greedy_one_does_not_harm_the_others() {
    let mut s = Scene::new();
    let (greedy, other) = (s.at(s.box_, "rotation"), s.at(s.over, "rotation"));
    let lists = "let n = 0; for (let i = 0; i < 300; i++) { const l = Array(5000).fill(i); l.push(l); n = i } n";
    s.write(&other, lists);
    for code in [
        "const k = []; for (let i = 0; i < 18; i++) { const l = Array(30000).fill(i); l.push(l); k.push(l) } k.length",
        "const k = []; for (let i = 0; i < 60; i++) { const l = Array(30000).fill(i); l.push(l); k.push(l) } k.length",
        "for (let i = 0; i < 2000; i++) { const o = {}; o.o = o } 5",
    ] {
        s.write(&greedy, code);
        let first = s.value(&greedy, 0);
        for frame in 0..10 {
            assert_eq!(s.value(&greedy, frame), first, "{code}: {frame}");
            assert_eq!(
                (s.fault(&other, frame), s.value(&other, frame)),
                (None, Value::Number(299.0)),
                "{code}: {frame}"
            );
        }
    }
}

#[test]
fn a_great_many_long_ones_all_work() {
    let mut s = Scene::new();
    for i in 0..300 {
        let code = format!("/*{}*/ var a = [{}]; {i}", "x".repeat(4000), "1,".repeat(3000));
        assert_eq!(s.run("rotation", &code, 0), [f64::from(i)]);
    }
}

#[test]
fn many_lines_that_begin_with_a_bracket_are_read_quickly() {
    let mut s = Scene::new();
    let start = std::time::Instant::now();
    let _ = s.wrong(&format!("x{}", "\n[0]".repeat(4900)));
    assert!(start.elapsed().as_secs() < 3, "{:?}", start.elapsed());
}
