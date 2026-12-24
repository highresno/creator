//! Writing, turning off, removing and turning into keyframes.

use crate::scene::Scene;
use app_expr::Scripts;
use app_project::{Driver, EditError, Place, Value};
use app_time::Frame;

#[test]
fn an_expression_can_be_written_changed_and_undone() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "position");
    s.write(&at, "wiggle(2,30)");
    s.write(&at, "value+[100,0]");
    assert_eq!(s.value(&at, 0), Value::Pair([1060.0, 540.0]));
    // The value under it is untouched and can still be changed.
    assert_eq!(s.store.project().value(&at, Frame(0)), Some(Value::Pair([960.0, 540.0])));
    s.edit(|e| e.change_value(&at, Frame(0), &Value::Pair([500.0, 540.0]), false));
    assert_eq!(s.value(&at, 0), Value::Pair([600.0, 540.0]));
    s.store.undo();
    s.store.undo();
    assert_eq!(s.saved(&at), "wiggle(2,30)");
    s.store.redo();
    assert_eq!(s.saved(&at), "value+[100,0]");
}

#[test]
fn an_expression_and_a_value_to_follow_replace_each_other() {
    let mut s = Scene::new();
    let (at, source) = (s.at(s.box_, "rotation"), s.at(s.over, "rotation"));
    s.edit(|e| e.add_driver(&at, Driver { component: None, source: source.clone(), source_component: None }));
    s.write(&at, "time");
    assert!(s.store.project().prop(&at).unwrap().drivers.is_empty());
    s.edit(|e| e.add_driver(&at, Driver { component: None, source: source.clone(), source_component: None }));
    assert_eq!(s.saved(&at), "");
    // One that follows gets what the expression makes.
    s.write(&source, "time * 20");
    assert_eq!(s.value(&at, 50), Value::Number(40.0));
}

#[test]
fn it_can_be_turned_off_and_on() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "rotation");
    s.write(&at, "time*20");
    s.edit(|e| app_expr::turn(e, &at, false));
    assert_eq!((s.value(&at, 25), s.saved(&at).as_str()), (Value::Number(0.0), "time*20"));
    s.write(&at, "time*30");
    assert_eq!(s.value(&at, 25), Value::Number(0.0));
    s.edit(|e| app_expr::turn(e, &at, true));
    assert_eq!(s.value(&at, 25), Value::Number(30.0));
}

#[test]
fn nothing_written_removes_it() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "rotation");
    s.write(&at, "time*20");
    s.write(&at, "  ");
    assert!(s.store.project().prop(&at).unwrap().expression.is_none());
    s.write(&at, "time*20");
    s.edit(|e| app_expr::remove(e, &at));
    assert_eq!(s.value(&at, 25), Value::Number(0.0));
}

#[test]
fn keyframes_move_as_the_expression_did() {
    let mut s = Scene::new();
    let cases = [
        ("rotation", "wiggle(1, 45)", 250),
        ("position", "value + [Math.sin(time) * 300, time * 40]", 250),
        ("rotation", "time * 30", 2),
        ("rotation", "time < 2 ? 0 : 90", 4),
        // So slow that two frames beside each other hardly differ.
        ("rotation", "time * time / 200", 60),
        ("solid_color", "[time / 10, 0, 1, 1]", 2),
        ("rotation", "12", 0),
    ];
    for (param, code, most) in cases {
        let at = s.at(s.box_, param);
        s.write(&at, code);
        let before: Vec<_> = (0..250).map(|f| s.value(&at, f)).collect();
        s.edit(|e| app_expr::to_keys(e, &at, &Scripts, None));
        let prop = s.store.project().prop(&at).unwrap().clone();
        assert!(prop.expression.is_none() && prop.keys.len() <= most, "{code}: {} keys", prop.keys.len());
        for (f, wanted) in before.iter().enumerate() {
            let found = prop.keyed_value(f as f64);
            let far = wanted.numbers().iter().zip(found.numbers()).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
            assert!(far < 2e-4, "{code} at {f}: {far}");
        }
        s.edit(|e| e.reset_value(&at));
    }
}

#[test]
fn a_value_that_can_not_have_keyframes_keeps_its_expression() {
    let mut s = Scene::new();
    let at = s.at(s.box_, "blend");
    s.write(&at, "time > 1 ? 'add' : 'normal'");
    let done = s.store.edit("test", Place::default(), |e| app_expr::to_keys(e, &at, &Scripts, None));
    assert!(matches!(done, Err(EditError::BadValue(_))));
    assert_ne!(s.saved(&at), "");
}
