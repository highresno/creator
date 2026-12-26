//! Clean Matte in the window: found by what others call it, and the black gone from what was filmed on black.

use crate::bench::Bench;
use app_commands::App;
use app_cutout::CutoutSetup;
use app_project::{Address, Family, Thing, Value, schema};
use egui::{Key, Modifiers};

fn app(bench: &mut Bench) -> &mut App {
    &mut bench.window().desk.app
}

fn search_for(bench: &mut Bench, words: &str) {
    bench.window().desk.run("app.search");
    bench.settle();
    bench.write(words);
    bench.settle();
}

/// A picture on black, with a soft light in the middle, in a comp of its own.
fn glow(folder: &std::path::Path) -> Bench {
    let path = folder.join("glow.png");
    // Black, with a soft light in the middle.
    let light = |x: u32, y: u32| {
        let far = (f64::from(x) - 320.0).hypot(f64::from(y) - 180.0);
        let light = (1.0 - far / 120.0).max(0.0) * 255.0;
        image::Rgb([light as u8, (light * 0.6) as u8, (light * 0.2) as u8])
    };
    image::RgbImage::from_fn(640, 360, light).save(&path).unwrap();
    let mut bench = Bench::open();
    bench.window().dropped(vec![path]);
    bench.until("the picture is in", |bench| app(bench).store.project().media().count() == 1);
    let media = app(&mut bench).store.project().media().next().unwrap().id;
    app(&mut bench).session.media.pick([Thing::Media(media)]);
    bench.window().desk.run("media.new_comp");
    bench
}

#[test]
fn he_finds_it_as_unmult_and_the_black_is_gone() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = glow(folder.path());
    let glow = app(&mut bench).comp().unwrap().layers().next().unwrap().id;
    bench.window().desk.run("layer.new_solid");
    let solid = app(&mut bench).selected()[0].track;
    app(&mut bench).reorder_tracks(&[solid], 0).unwrap();
    app(&mut bench).pick([glow]);
    bench.settle();
    let before = bench.picture("clean_matte_before");

    search_for(&mut bench, "unmult");
    bench.picture("clean_matte_search");
    bench.key(Modifiers::NONE, Key::Enter);
    bench.settle();
    let effect = {
        let on = app(&mut bench).store.project().layer(glow).unwrap().items.of(Family::Effect);
        assert_eq!(on.iter().map(|i| i.kind.as_str()).collect::<Vec<_>>(), [schema::CLEAN_MATTE]);
        on[0].id
    };
    let from = Address::new(Thing::Item(effect), "matte_from");
    app(&mut bench).set_value(&from, |_| Value::Choice("brightness".into())).unwrap();
    let after = bench.picture("clean_matte_brightness");
    assert_ne!(before.at(500, 260), after.at(500, 260), "what lies behind is seen where it was black");
}

#[test]
fn an_edge_is_found_before_he_looks_and_he_is_told_when_it_can_not_be() {
    let folder = tempfile::tempdir().unwrap();
    let mut bench = glow(folder.path());
    // Nothing that could run a model.
    bench.window().link_cutouts(CutoutSetup::new(folder.path().join("cutouts"), 1 << 30, None));
    bench.window().desk.run("layer.select_all");
    bench.window().desk.run("effect.clean_matte");
    let effect = app(&mut bench).selected()[0].items.of(Family::Effect)[0].id;
    for (param, value) in [("matte_hair", Value::Number(20.0)), ("matte_hair_by", Value::choice("model"))] {
        app(&mut bench).set_value(&Address::new(Thing::Item(effect), param), |_| value.clone()).unwrap();
    }
    bench.until("it is tried", |bench| app(bench).cutouts.link().unwrap().has_failed());
    bench.settle();
    bench.picture("clean_matte_no_model");
}
