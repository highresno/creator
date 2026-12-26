//! A picture without colour, and the same picture smaller and smaller.

use crate::SolveFault;

/// A picture without colour, row by row, from 0 to 1. Pixel 0 has its middle at 0.5.
#[derive(Debug, Clone, PartialEq)]
pub struct Gray {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Gray {
    pub fn new(width: usize, height: usize, values: Vec<f32>) -> Result<Self, SolveFault> {
        if width < 64 || height < 64 || values.len() != width * height {
            return Err(SolveFault::Picture);
        }
        Ok(Self { width, height, values })
    }

    pub fn size(&self) -> [usize; 2] {
        [self.width, self.height]
    }

    pub(crate) fn value(&self, x: usize, y: usize) -> f32 {
        self.values.get(y * self.width + x).copied().unwrap_or(0.0)
    }

    /// Between the pixels. `x` and `y` count from the middle of the first pixel. `None` = outside.
    pub(crate) fn between(&self, x: f32, y: f32) -> Option<f32> {
        if !(x >= 0.0 && y >= 0.0 && x < (self.width - 1) as f32 && y < (self.height - 1) as f32) {
            return None;
        }
        let (left, top) = (x as usize, y as usize);
        let (fx, fy) = (x - left as f32, y - top as f32);
        let at = top * self.width + left;
        let row = self.values.get(at..at + 2)?;
        let under = self.values.get(at + self.width..at + self.width + 2)?;
        let ([a, b], [c, d]) = (row, under) else { return None };
        Some((a + (b - a) * fx) * (1.0 - fy) + (c + (d - c) * fx) * fy)
    }

    /// Half as large, softened first so that nothing flickers.
    fn half(&self) -> Self {
        let (width, height) = (self.width / 2, self.height / 2);
        let soft = |a: f32, b: f32, c: f32, d: f32| (a + 3.0 * b + 3.0 * c + d) / 8.0;
        let across: Vec<f32> = (0..self.height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let at = |d: isize| self.value((2 * x).saturating_add_signed(d).min(self.width - 1), y);
                    soft(at(-1), at(0), at(1), at(2))
                })
            })
            .collect();
        let values = (0..height)
            .flat_map(|y| {
                let across = &across;
                (0..width).map(move |x| {
                    let at = |d: isize| {
                        let row = (2 * y).saturating_add_signed(d).min(self.height - 1);
                        across.get(row * width + x).copied().unwrap_or(0.0)
                    };
                    soft(at(-1), at(0), at(1), at(2))
                })
            })
            .collect();
        Self { width, height, values }
    }
}

/// The picture, half of it, half of that. The first is the largest.
#[derive(Debug, Clone)]
pub struct Steps(Vec<Gray>);

impl Steps {
    pub fn of(picture: Gray) -> Self {
        let mut all = vec![picture];
        while let Some(last) = all.last()
            && all.len() < 6
            && last.width.min(last.height) >= 90
        {
            all.push(last.half());
        }
        Self(all)
    }

    pub(crate) fn all(&self) -> &[Gray] {
        &self.0
    }

    pub(crate) fn full(&self) -> Option<&Gray> {
        self.0.first()
    }
}
