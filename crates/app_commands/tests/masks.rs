//! Masks: who gets one, who shares one, and what it moves with.

#![cfg(test)]

use app_commands::{App, HeldKeys, Pointer, Pressed, Registry, ViewTool};
use app_project::{Address, Family, ItemId, LayerId, MaskId, Thing, Value};
use app_time::Frame;

fn run(app: &mut App, id: &str) {
    Registry::default().run(id, app).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

fn app(commands: &[&str]) -> App {
    let mut app = App::default();
    commands.iter().for_each(|id| run(&mut app, id));
    app
}

fn layers(app: &App) -> Vec<LayerId> {
    app.comp().unwrap().layers().map(|l| l.id).collect()
}

/// The effects of a layer, and the mask each one uses.
fn masks(app: &App, layer: LayerId) -> Vec<(ItemId, Option<MaskId>)> {
    let effects = app.store.project().items(Thing::Layer(layer)).unwrap().of(Family::Effect);
    effects.iter().map(|e| (e.id, app.mask_of(e.id))).collect()
}

fn move_to(app: &mut App, layer: LayerId, to: [f64; 2]) {
    let at = Address::layer(layer, "position");
    app.store.edit("move", app.place(), |e| e.change_value(&at, Frame(0), &Value::Pair(to), false)).unwrap();
}

/// A mask on the open layer with a rectangle in it.
fn boxed(commands: &[&str]) -> App {
    let mut app = app(commands);
    app.session.view_tool = ViewTool::Rectangle;
    let at = |at| Pointer { at, pixel: 1.0, pressure: 1.0, held: HeldKeys::default() };
    let Pressed::Drag(mut drag) = app.tool_press(at([100.0, 100.0]), None).unwrap() else { panic!("no drag") };
    drag.moved(&mut app, at([400.0, 300.0])).unwrap();
    drag.end(&mut app).unwrap();
    app
}

/// Around the first shape of the open mask, in the comp.
fn corners(app: &App) -> Vec<[i64; 2]> {
    let shapes = app.tool_shapes(app.holder().unwrap());
    shapes[0].points().map(|(_, at)| at.map(|n| n.round() as i64)).collect()
}

#[test]
fn every_picked_layer_gets_an_empty_mask_of_its_own() {
    let mut a = app(&["layer.new_solid", "layer.new_empty", "layer.new_solid", "layer.select_all", "mask.new"]);
    let all = layers(&a);
    let own: Vec<_> = all.iter().filter_map(|l| masks(&a, *l).first().and_then(|(_, m)| *m)).collect();
    assert_eq!(own.len(), 2, "an empty layer has nothing to cut");
    assert_ne!(own[0], own[1]);
    assert_eq!(a.session.parts.len(), 2, "the new effects are picked, so what he draws next goes in the mask");
    assert!(own.iter().all(|m| a.shape_items(Thing::Mask(*m)).is_empty()), "nothing is hidden before he draws");
    a.store.undo().unwrap();
    assert!(a.comp().unwrap().masks().next().is_none(), "one step");
}

#[test]
fn a_gradient_goes_in_the_open_mask_or_a_new_one() {
    let mut a = app(&["layer.new_solid", "mask.gradient", "mask.layer", "mask.gradient"]);
    let layer = layers(&a)[0];
    let effects = masks(&a, layer);
    assert_eq!(effects.len(), 1, "the first made a mask, the rest went into it");
    let shapes = a.shape_items(Thing::Mask(effects[0].1.unwrap()));
    assert_eq!(shapes.iter().map(|s| s.kind.as_str()).collect::<Vec<_>>(), ["gradient", "matte", "gradient"]);
    assert_eq!(a.picked_shapes(a.holder().unwrap()), [shapes[2].id]);
    // With the layer picked and not its effect, a new mask begins.
    a.session.parts.clear();
    run(&mut a, "mask.gradient");
    assert_eq!(masks(&a, layer).len(), 2);
}

#[test]
fn a_mask_effect_without_a_mask_is_filled_first() {
    let mut a = app(&["layer.new_solid", "effect.mask"]);
    let effect = masks(&a, layers(&a)[0])[0].0;
    a.session.parts = [effect].into();
    run(&mut a, "mask.new");
    let after = masks(&a, layers(&a)[0]);
    assert_eq!((after.len(), after[0].0), (1, effect));
    assert!(after[0].1.is_some());
}

#[test]
fn a_new_brush_is_one_more_part_of_the_open_mask() {
    let mut a = app(&["layer.new_solid"]);
    assert_eq!(Registry::default().why_not("mask.brush", &a).map(|why| why.0), Some("no_mask_open"));
    run(&mut a, "mask.new");
    let mask = Thing::Mask(a.active_mask().unwrap());
    run(&mut a, "mask.brush");
    assert_eq!((a.session.view_tool, a.shape_items(mask).len()), (ViewTool::Brush, 1));
    assert_eq!(a.picked_shapes(mask), [a.shape_items(mask)[0].id]);
    run(&mut a, "mask.brush");
    assert_eq!(a.shape_items(mask).len(), 1, "one that waits for its first stroke is used first");
}

#[test]
fn an_effect_has_two_sides_its_values_and_its_mask() {
    let mut a = app(&["layer.new_solid", "layer.new_solid", "layer.select_all", "effect.gaussian_blur"]);
    let all = layers(&a);
    let effects: Vec<_> = all.iter().map(|l| masks(&a, *l)[0].0).collect();
    assert!(effects.iter().all(|e| !a.is_at_mask(*e)));
    a.pick_masks_of(effects.clone());
    assert!(!a.is_at_mask(effects[0]), "it has none yet");
    a.give_new_drawn(&Address::new(Thing::Item(effects[0]), "mask")).unwrap();
    assert!(effects.iter().all(|e| a.is_at_mask(*e)));
    assert_ne!(masks(&a, all[0])[0].1, masks(&a, all[1])[0].1);
    a.pick_effects(effects.clone());
    assert!(!a.is_at_mask(effects[0]));
    // What he picks in the mask is on that side.
    let (step, mask) = ("t", masks(&a, all[0])[0].1.unwrap());
    let add = |e: &mut app_project::Edit<'_>| e.add_item(Thing::Mask(mask), Family::Shape, "gradient");
    let part = a.store.edit(step, a.place(), add).unwrap();
    a.pick_shapes([part]);
    assert!(a.is_at_mask(effects[0]) && !a.is_at_mask(effects[1]));
    // The Mask effect has only the one.
    run(&mut a, "mask.new");
    assert!(a.session.parts.iter().all(|e| a.is_at_mask(*e)));
}

#[test]
fn layers_share_a_mask_and_one_can_get_its_own() {
    let mut a = app(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "mask.gradient"]);
    let all = layers(&a);
    let first = a.active_mask().unwrap();
    a.pick([all[0], all[1]]);
    a.link_drawn(first).unwrap();
    assert_eq!(a.mask_users(first), 3);
    // On one: only that one stops sharing.
    a.pick([all[0]]);
    let field = Address::new(Thing::Item(masks(&a, all[0])[0].0), "mask");
    a.give_own_drawn(&field).unwrap();
    let own = masks(&a, all[0])[0].1.unwrap();
    assert!(own != first && a.mask_users(first) == 2);
    assert_eq!(a.shape_items(Thing::Mask(own)).len(), 1, "it looks like the one it had");
    a.give_new_drawn(&field).unwrap();
    let new = masks(&a, all[0])[0].1.unwrap();
    assert!(new != own && a.shape_items(Thing::Mask(new)).is_empty(), "a new one is empty");
}

#[test]
fn a_mask_let_go_of_stays_where_it_is() {
    let mut a = boxed(&["layer.new_solid"]);
    let layer = layers(&a)[0];
    let before = corners(&a);
    move_to(&mut a, layer, [300.0, 200.0]);
    let moved = corners(&a);
    assert_ne!(moved, before, "it follows the layer it was made on");
    run(&mut a, "mask.follow");
    assert_eq!(corners(&a), moved);
    move_to(&mut a, layer, [0.0, 0.0]);
    assert_eq!(corners(&a), moved);
    run(&mut a, "mask.follow");
    assert_eq!(corners(&a), moved, "tied again where it is");
    move_to(&mut a, layer, [10.0, 0.0]);
    assert_ne!(corners(&a), moved);
}

#[test]
fn a_mask_stays_when_the_layer_it_followed_is_deleted() {
    let mut a = boxed(&["layer.new_solid", "layer.new_solid"]);
    let [first, second] = layers(&a)[..] else { panic!() };
    let mask = a.active_mask().unwrap();
    a.pick([first]);
    a.link_drawn(mask).unwrap();
    move_to(&mut a, second, [300.0, 200.0]);
    let before = corners(&a);
    a.store.edit("delete", a.place(), |e| e.remove(&[Thing::Layer(second)], Frame(0))).unwrap();
    assert_eq!(a.store.project().mask(mask).unwrap().follows, None);
    assert_eq!(corners(&a), before);
}

#[test]
fn unused_masks_are_cleaned_away() {
    let mut a = app(&["layer.new_solid", "mask.new", "mask.new"]);
    // The second is inside the first one's layer too; take away its effect.
    run(&mut a, "part.delete");
    assert_eq!(a.comp().unwrap().masks().count(), 2);
    run(&mut a, "mask.purge");
    assert_eq!(a.comp().unwrap().masks().count(), 1);
    assert!(Registry::default().why_not("mask.purge", &a).is_some());
}

#[test]
fn he_is_told_when_a_mask_can_only_see_half_of_a_clip_he_cut() {
    for (how, is_told) in [("add", false), ("subtract", false), ("intersect", true)] {
        let mut a = app(&["layer.new_solid", "layer.new_solid", "mask.new"]);
        let first = Thing::Mask(a.active_mask().unwrap());
        a.store.edit("shape", a.place(), |e| e.add_item(first, Family::Shape, "outline")).unwrap();
        run(&mut a, "mask.layer");
        let comp = a.comp().unwrap().clone();
        let mask = comp.masks().next().unwrap();
        let part = mask.items.of(Family::Shape).iter().find(|s| s.kind.as_str() == "matte").unwrap().id;
        let user = comp.layers().find(|l| !masks(&a, l.id).is_empty()).unwrap().id;
        let source = comp.layers().find(|l| l.id != user).unwrap().id;
        let made = a.store.edit("set", a.place(), |e| {
            let to = Value::Ref(Some(Thing::Layer(source)));
            e.change_value(&Address::new(Thing::Item(part), "layer"), Frame(0), &to, false)?;
            e.change_value(&Address::new(Thing::Item(part), "combine"), Frame(0), &Value::choice(how), false)
        });
        made.unwrap();
        a.razor(&[source], Frame(10)).unwrap();
        let told = a.notices.iter().any(|n| n.label == "message.half_missed");
        assert_eq!(told, is_told, "{how}");
        let parts = a.store.project().mask(mask.id).unwrap().items.of(Family::Shape).len();
        assert_eq!(parts, if is_told { 2 } else { 3 }, "{how}");
    }
}

#[test]
fn he_is_told_when_others_are_uncovered_by_what_he_deletes() {
    let mut a = app(&["layer.new_solid", "layer.new_solid", "layer.new_solid", "mask.new", "mask.layer"]);
    let all = layers(&a);
    let first = a.active_mask().unwrap();
    a.pick([all[1], all[2]]);
    a.link_drawn(first).unwrap();
    let mask = a.store.project().mask(first).unwrap();
    let part = mask.items.of(Family::Shape).iter().find(|s| s.kind.as_str() == "matte").unwrap().id;
    let to = Value::Ref(Some(Thing::Layer(all[0])));
    a.set_value(&Address::new(Thing::Item(part), "layer"), |_| to.clone()).unwrap();
    a.notices.clear();
    a.pick([all[0]]);
    run(&mut a, "layer.delete");
    let said: Vec<_> = a.notices.iter().map(|n| (n.label, n.about.as_str(), n.undo)).collect();
    assert_eq!(said, [("message.layers_needed_it", "2", Some("edit.undo"))]);
    run(&mut a, "edit.undo");
    a.notices.clear();
    a.pick(all);
    run(&mut a, "layer.delete");
    assert!(a.notices.is_empty(), "nobody is left to be uncovered");
}
