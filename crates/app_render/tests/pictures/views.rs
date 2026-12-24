//! How the light of a comp is shown, and what an export gets.

use crate::scene::{RED, Scene, near};
use app_media::FilmColor;
use app_project::{ColorView, Thing, Value};

fn look(scene: &mut Scene, view: ColorView) {
    let comp = scene.comp;
    scene.edit(|e| {
        e.comp(comp)?.color_view = view;
        Ok(())
    });
}

fn deliver(scene: &mut Scene, color: FilmColor, alpha: bool) -> app_media::RgbaImage {
    let shot = scene.shot();
    scene.renderer.deliver(scene.store.project(), &shot, &scene.sources, (color, alpha)).unwrap()
}

fn first(image: &app_media::RgbaImage) -> [f32; 4] {
    image.pixels[0].map(|n| f32::from(n) / 65_535.0)
}

#[test]
fn a_view_changes_what_is_seen_and_not_the_light() {
    let mut scene = Scene::new();
    scene.solid([1.0; 4]);
    let more = Thing::Layer(scene.solid([1.0; 4]));
    scene.set(more, "blend", Value::choice("add"));
    // Twice as bright as white.
    for (view, wanted) in
        [(ColorView::Standard, 1.0), (ColorView::Agx, 0.8737), (ColorView::HdrPq, 0.6707), (ColorView::HdrHlg, 0.7543)]
    {
        look(&mut scene, view);
        let is = scene.shown(1).at(5, 5);
        assert!((is[0] - wanted).abs() < 0.006, "{view:?}: {is:?} should be {wanted}");
        assert_eq!(scene.light().at(5, 5), [2.0, 2.0, 2.0, 1.0]);
    }
}

#[test]
fn a_film_gets_exactly_what_the_viewer_shows() {
    let mut scene = Scene::new();
    scene.solid([0.2, 0.6, 0.9, 1.0]);
    for view in [ColorView::Standard, ColorView::Agx] {
        look(&mut scene, view);
        let image = deliver(&mut scene, FilmColor::Rec709, false);
        assert_eq!((image.size, image.pixels.len()), ([64, 32], 64 * 32));
        near(first(&image), scene.shown(1).at(0, 0));
    }
}

#[test]
fn a_film_keeps_what_is_see_through_or_lies_on_black() {
    let mut scene = Scene::new();
    let layer = Thing::Layer(scene.solid(RED));
    scene.set(layer, "opacity", Value::Number(50.0));
    near(first(&deliver(&mut scene, FilmColor::Rec709, true)), [1.0, 0.0, 0.0, 0.5]);
    near(first(&deliver(&mut scene, FilmColor::Rec709, false)), [0.735, 0.0, 0.0, 1.0]);
}

#[test]
fn every_kind_of_film_comes_back_as_the_same_light() {
    for code in ["display_p3", "rec2020", "rec2100_pq", "rec2100_hlg"] {
        let film = FilmColor::from_profile(code).unwrap();
        let profile = app_color::profile(code).unwrap();
        let mut scene = Scene::new();
        scene.solid([0.2, 0.6, 0.9, 1.0]);
        let mut light = app_color::PLAIN.to_linear([0.2, 0.6, 0.9]);
        // Only an HDR film has room for light above white.
        if profile.is_bright() {
            let more = Thing::Layer(scene.solid([1.0; 4]));
            scene.set(more, "blend", Value::choice("add"));
            light = light.map(|n| n + 1.0);
        }
        let [r, g, b, _] = first(&deliver(&mut scene, film, false)).map(f64::from);
        let back = profile.to_linear([r, g, b]);
        for (is, wanted) in back.iter().zip(light) {
            assert!((is - wanted).abs() < 0.01, "{code}: {back:?} should be {light:?}");
        }
    }
}
