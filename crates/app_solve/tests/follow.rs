//! Points are followed through made pictures that slide.

use app_solve::{Follower, Gray, Seen, SolveFault};

/// Soft spots, moved by a part of a pixel, and a slowly brighter picture.
fn picture(moved: [f32; 2], bright: f32) -> Result<Gray, SolveFault> {
    let (width, height) = (320, 200);
    let mut values = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let (x, y) = (x as f32 - moved[0], y as f32 - moved[1]);
            let value = (x * 0.31).sin() * (y * 0.27).cos()
                + (x * 0.13 + y * 0.19).sin() * 0.7
                + (y * 0.41 - x * 0.07).cos() * 0.5;
            values.push(0.5 + value * 0.15 + bright);
        }
    }
    Gray::new(width, height, values)
}

#[test]
fn points_go_with_the_picture() -> Result<(), SolveFault> {
    let mut follower = Follower::new(120);
    let first: Vec<Seen> = follower.push(picture([0.0; 2], 0.0)?, &()).to_vec();
    assert!(first.len() > 60, "{}", first.len());
    let mut last = Vec::new();
    for step in 1..=10 {
        let step = step as f32;
        last = follower.push(picture([step * 1.3, step * -0.7], step * 0.01)?, &()).to_vec();
    }
    let mut kept = 0;
    for now in &last {
        let Some(then) = first.iter().find(|s| s.point == now.point) else { continue };
        let off = (now.at[0] - then.at[0] - 13.0).hypot(now.at[1] - then.at[1] + 7.0);
        assert!(off < 0.3, "{off}");
        kept += 1;
    }
    assert!(kept > 40, "{kept}");
    Ok(())
}

#[test]
fn nothing_is_found_where_it_is_left_out() -> Result<(), SolveFault> {
    let mut follower = Follower::new(120);
    let left = |at: [f64; 2]| at[0] < 160.0;
    for step in 0..5 {
        let seen = follower.push(picture([step as f32 * -3.0, 0.0], 0.0)?, &left);
        assert!(!seen.is_empty() && seen.iter().all(|s| s.at[0] >= 160.0));
    }
    Ok(())
}

#[test]
fn a_picture_that_is_not_what_it_says_is_refused() {
    assert!(Gray::new(320, 200, vec![0.0; 10]).is_err());
    assert!(Gray::new(8, 8, vec![0.0; 64]).is_err());
}
