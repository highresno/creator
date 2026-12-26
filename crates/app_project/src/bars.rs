//! Cinema bars: what of the frame they leave free. The engine that draws them and the viewer where he drags their edge
//! both ask here.

/// Bars in a comp, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CineBars {
    pub comp: [f64; 2],
    /// They are over and under the picture. If not they are beside it.
    pub is_over: bool,
    /// How high or wide each of them is now.
    pub size: f64,
}

/// Width for a height of 1. `None` = he has written it himself.
fn ratio_of(format: &str) -> Option<f64> {
    Some(match format {
        "2_39" => 2.39,
        "2_35" => 2.35,
        "2_00" => 2.0,
        "1_85" => 1.85,
        "16_9" => 16.0 / 9.0,
        "4_3" => 4.0 / 3.0,
        "1_1" => 1.0,
        "9_16" => 9.0 / 16.0,
        _ => return None,
    })
}

impl CineBars {
    /// `own` = the ratio he has written, `amount` = how far in they are, 0 to 1. `None` = there are none.
    pub fn new(comp: [f64; 2], format: &str, own: f64, amount: f64) -> Option<Self> {
        let ([w, h], ratio) = (comp, ratio_of(format).unwrap_or(own).max(0.01));
        let is_over = ratio > w / h;
        let whole = if is_over { (h - w / ratio) / 2.0 } else { (w - h * ratio) / 2.0 };
        // On whole pixels when they are all the way in, so their edge is sharp.
        let size = whole.round() * amount.clamp(0.0, 1.0);
        (size > 0.0).then_some(Self { comp, is_over, size })
    }

    /// Left, top, right, bottom of what is free. A side without a bar is far away.
    pub fn free(&self) -> [f64; 4] {
        const FAR: f64 = 1e6;
        let ([w, h], size) = (self.comp, self.size);
        if self.is_over { [-FAR, size, FAR, h - size] } else { [size, -FAR, w - size, FAR] }
    }

    /// The two edges he can drag, from end to end.
    pub fn edges(&self) -> [[[f64; 2]; 2]; 2] {
        let ([w, h], size) = (self.comp, self.size);
        if self.is_over {
            [size, h - size].map(|y| [[0.0, y], [w, y]])
        } else {
            [size, w - size].map(|x| [[x, 0.0], [x, h]])
        }
    }

    /// The ratio that gives bars of this size when they are so far in. They stay on the sides they are on.
    pub fn ratio_for(&self, size: f64, amount: f64) -> f64 {
        const LEAST_FREE: f64 = 0.05;
        let ([w, h], whole) = (self.comp, size.max(0.0) / amount.max(1e-3));
        let left = |side: f64| (side - 2.0 * whole).max(side * LEAST_FREE);
        if self.is_over { w / left(h) } else { left(w) / h }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UHD: [f64; 2] = [3840.0, 2160.0];

    #[test]
    fn they_lie_where_the_format_says() {
        let wide = CineBars::new(UHD, "2_39", 0.0, 1.0).unwrap();
        assert_eq!((wide.is_over, wide.size), (true, 277.0));
        let tall = CineBars::new(UHD, "9_16", 0.0, 1.0).unwrap();
        assert_eq!((tall.is_over, tall.size), (false, 1313.0));
        assert_eq!(CineBars::new(UHD, "2_39", 0.0, 0.5).unwrap().size, 138.5);
        assert_eq!(CineBars::new(UHD, "16_9", 0.0, 1.0), None);
        assert_eq!(CineBars::new(UHD, "2_39", 0.0, 0.0), None);
    }

    #[test]
    fn the_ratio_for_an_edge_gives_that_edge_back() {
        for format in ["2_39", "4_3"] {
            for amount in [1.0, 0.5] {
                let bars = CineBars::new(UHD, format, 0.0, amount).unwrap();
                let ratio = bars.ratio_for(300.0, amount);
                let new = CineBars::new(UHD, "own", ratio, amount).unwrap();
                assert!((new.size - 300.0).abs() <= 0.5, "{format} {amount}: {new:?}");
            }
        }
    }
}
