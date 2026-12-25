use crate::scene::Scene;
use app_project::graph::{Flow, GraphInput, Socket};
use app_project::{Address, LayerId, Name, Thing, Value};
use app_time::Frame;

/// An input made from the radius of a blur, wired to it.
fn with_input(s: &mut Scene) -> (app_project::ItemId, String) {
    let (blur, graph, start) = (s.add("gaussian_blur"), s.graph, s.start);
    s.number(blur, "radius", 25.0);
    let to = Socket::new(blur, "radius");
    let key = s.edit(|e| {
        let key = e.input_for(graph, &to)?;
        e.link(graph, &Socket::new(start, key.as_str()), &to)?;
        Ok(key)
    });
    (blur, key.as_str().to_owned())
}

#[test]
fn an_input_is_like_the_value_it_came_from_and_is_the_layers_own() {
    let mut s = Scene::new();
    let (blur, key) = with_input(&mut s);
    let at = Address::new(Thing::Item(s.effect), &key);
    let spec = s.store.project().spec(&at).unwrap();
    assert_eq!((spec.min, spec.max, &spec.name), (Some(0.0), Some(2000.0), &Some(Name::Word("param.radius".into()))));
    assert_eq!(s.store.project().prop(&at).unwrap().base, Value::Number(25.0));
    let effect = s.effect;
    s.number(effect, &key, 40.0);
    assert_eq!(s.arrives(blur, "radius"), Some(Value::Number(40.0)));
    // A new default is for new users only.
    let graph = s.graph;
    s.edit(|e| {
        e.input(graph, &key)?.default = Value::Number(7.0);
        Ok(())
    });
    assert_eq!(s.arrives(blur, "radius"), Some(Value::Number(40.0)));
}

#[test]
fn a_new_input_reaches_layers_on_locked_tracks_too() {
    let mut s = Scene::new();
    let layer: LayerId = s.layer;
    s.edit(|e| {
        let track = e.project().layer(layer).unwrap().track;
        e.track(track)?.locked = true;
        Ok(())
    });
    let (_, key) = with_input(&mut s);
    assert!(s.store.project().prop(&Address::new(Thing::Item(s.effect), &key)).is_some());
}

#[test]
fn an_input_that_goes_leaves_nothing_behind() {
    let mut s = Scene::new();
    let (blur, key) = with_input(&mut s);
    let (graph, effect) = (s.graph, s.effect);
    s.edit(|e| e.remove_input(graph, &key));
    assert!(s.home().inputs.is_empty() && s.home().links_into(blur).count() == 0);
    assert!(s.store.project().params(Thing::Item(effect)).unwrap().get(&key).is_none());
    assert_eq!(s.arrives(blur, "radius"), Some(Value::Number(25.0)));
}

#[test]
fn an_input_goes_no_further_than_what_it_drives() {
    let mut s = Scene::new();
    let (_, key) = with_input(&mut s);
    let graph = s.graph;
    s.edit(|e| {
        let range = &mut e.input(graph, &key)?.range;
        (range.min, range.max) = (Some(-50.0), Some(9999.0));
        Ok(())
    });
    let range = s.home().inputs[0].range;
    assert_eq!((range.min, range.max), (Some(0.0), Some(2000.0)));
    // Tighter is his choice, and the value on the layer follows.
    s.edit(|e| {
        e.input(graph, &key)?.range.max = Some(10.0);
        Ok(())
    });
    let at = Address::new(Thing::Item(s.effect), &key);
    assert_eq!(s.store.project().prop(&at).unwrap().base, Value::Number(10.0));
}

#[test]
fn sections_keep_their_inputs_together() {
    let mut s = Scene::new();
    let graph = s.graph;
    let (a, b, c, section) = s.edit(|e| {
        let mut add = |n| e.add_input(graph, GraphInput::value(Name::own(n), Value::Number(0.0)));
        let (a, b, c) = (add("a")?, add("b")?, add("c")?);
        let section = e.add_section(graph, Some(a.as_str()))?;
        Ok((a, b, c, section))
    });
    let order = |s: &Scene| s.home().inputs.iter().map(|i| i.key.clone()).collect::<Vec<_>>();
    assert_eq!(order(&s), [b.clone(), c.clone(), a.clone()]);
    s.edit(|e| e.switch_section(graph, section.as_str()));
    let switch = s.home().section(section.as_str()).unwrap().switch.clone().unwrap();
    s.edit(|e| e.order_inputs(graph, &[switch.clone(), c.clone(), section.clone(), b.clone(), a.clone()]));
    assert_eq!(order(&s), [switch, c, b, a]);
    assert!(s.home().section(section.as_str()).unwrap().switch.is_none(), "dragged out, it is a plain value");
    s.edit(|e| e.remove_section(graph, section.as_str()));
    assert!(s.home().inputs.iter().all(|i| i.section.is_none()));
}

#[test]
fn a_dropdown_input_follows_the_menu_it_drives() {
    let mut s = Scene::new();
    let (menu, graph, start) = (s.add("menu_switch"), s.graph, s.start);
    let to = Socket::new(menu, "menu_item");
    let key = s.edit(|e| {
        let key = e.input_for(graph, &to)?;
        e.link(graph, &Socket::new(start, key.as_str()), &to)?;
        e.add_line(graph, menu, Flow::Number, Some(Name::own("Third")))?;
        Ok(key)
    });
    let last = s.home().list(menu)[2].key.as_str().to_owned();
    s.number(menu, &last, 3.0);
    let effect = s.effect;
    s.set(effect, key.as_str(), Value::choice(&last));
    assert_eq!(s.out(menu), 3.0);
}

#[test]
fn a_value_that_moves_goes_on_moving_when_it_becomes_an_input() {
    let mut s = Scene::new();
    let (blur, graph, start) = (s.add("gaussian_blur"), s.graph, s.start);
    let inside = Address::new(Thing::Item(blur), "radius");
    s.edit(|e| {
        e.set_key(&inside, Frame(0), &Value::Number(10.0))?;
        e.set_key(&inside, Frame(20), &Value::Number(50.0))
    });
    let to = Socket::new(blur, "radius");
    let key = s.edit(|e| {
        let key = e.input_for(graph, &to)?;
        e.link(graph, &Socket::new(start, key.as_str()), &to)?;
        Ok(key)
    });
    let project = s.store.project();
    let mine = project.prop(&Address::new(Thing::Item(s.effect), key.as_str())).unwrap();
    let keys: Vec<_> = mine.keys.iter().map(|k| (k.frame.0, k.value.clone())).collect();
    assert_eq!(keys, [(0, Value::Number(10.0)), (20, Value::Number(50.0))]);
    assert!(!project.prop(&inside).unwrap().is_animated());
}
