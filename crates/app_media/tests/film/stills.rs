//! Pictures that stand still.

use app_media::{Layout, MediaError, look_into, read_still, to_rgba};
use app_project::MediaKind;
use image::{DynamicImage, ImageBuffer, Rgba};

#[test]
fn every_kind_of_picture_keeps_its_colours() {
    let dir = tempfile::tempdir().unwrap();
    let image =
        ImageBuffer::from_fn(
            64,
            40,
            |x, _| if x < 32 { Rgba([200_u8, 40, 40, 255]) } else { Rgba([20, 60, 220, 255]) },
        );
    for kind in ["png", "jpg", "tif", "webp", "bmp", "gif", "tga"] {
        let path = dir.path().join(format!("picture.{kind}"));
        let image = DynamicImage::from(image.clone());
        if kind == "jpg" {
            image.into_rgb8().save(&path).unwrap()
        } else {
            image.save(&path).unwrap()
        }
        let details = look_into(&path).unwrap();
        assert_eq!(
            (details.facts.kind, details.facts.size, details.facts.fps),
            (MediaKind::Image, [64, 40], None),
            "{kind}"
        );
        let read = to_rgba(&read_still(&path).unwrap());
        for (x, colour) in [(10, [200, 40, 40]), (50, [20, 60, 220])] {
            let got = read.pixels[20 * 64 + x];
            let off = (0..3).map(|c| (i32::from(got[c]) / 257 - colour[c]).abs()).max().unwrap();
            assert!(off <= 8, "{kind}: {got:?} is not {colour:?}");
        }
    }
}

#[test]
fn deep_pictures_stay_deep() {
    let dir = tempfile::tempdir().unwrap();
    let deep =
        ImageBuffer::from_fn(16, 16, |x, y| Rgba([(x * 4000 + 1) as u16, (y * 4000 + 3) as u16, 65_535, 30_001]));
    let path = dir.path().join("deep.png");
    deep.save(&path).unwrap();
    let details = look_into(&path).unwrap().picture.unwrap();
    assert_eq!((details.bits, details.alpha), (16, true));
    assert_eq!(to_rgba(&read_still(&path).unwrap()).pixels[2 * 16 + 5], [20_001, 8003, 65_535, 30_001]);

    // Light above white, as from Blender, is still there.
    let bright = ImageBuffer::from_fn(16, 16, |_, _| Rgba([4.5_f32, 0.25, 0.0, 1.0]));
    let path = dir.path().join("bright.exr");
    DynamicImage::from(bright).save(&path).unwrap();
    assert_eq!(look_into(&path).unwrap().color_profile, Some("linear"));
    let picture = read_still(&path).unwrap();
    assert_eq!(picture.layout(), Layout::RgbaF32);
    let first = picture.plane(0).unwrap().row(0, 16)[..4].try_into().unwrap();
    assert_eq!(f32::from_le_bytes(first), 4.5);
}

/// Every program that writes OpenEXR multiplies the colour with alpha. Our pictures have it alone.
#[test]
fn an_exr_with_soft_edges_has_the_colour_it_was_made_with() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("soft.exr");
    DynamicImage::from(ImageBuffer::from_fn(16, 16, |_, _| Rgba([0.25_f32, 0.5, 0.0, 0.5]))).save(&path).unwrap();
    let picture = read_still(&path).unwrap();
    let first = picture.plane(0).unwrap().row(0, 16).as_chunks::<4>().0;
    assert_eq!(first.iter().take(4).map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>(), [0.5, 1.0, 0.0, 0.5]);
}

#[test]
fn a_broken_picture_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("half.png");
    ImageBuffer::from_fn(300, 300, |x, y| Rgba([(x * y) as u8, x as u8, y as u8, 255])).save(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    assert!(matches!(read_still(&path), Err(MediaError::Damaged(_))), "{:?}", read_still(&path));
}
