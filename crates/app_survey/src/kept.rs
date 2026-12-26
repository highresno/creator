use app_solve::Seen;

/// Where every point was seen in every frame, in the film's own pixels.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Followed {
    /// The frame of the film the first of them is.
    pub first: i64,
    pub size: [u32; 2],
    pub frames: Vec<Vec<Seen>>,
}

/// What such a file begins with. Another number when it is written in another way.
const MARK: &[u8; 8] = b"follow01";

impl Followed {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MARK.to_vec();
        out.extend(self.first.to_le_bytes());
        self.size.iter().for_each(|n| out.extend(n.to_le_bytes()));
        out.extend((self.frames.len() as u32).to_le_bytes());
        for frame in &self.frames {
            out.extend((frame.len() as u32).to_le_bytes());
            for Seen { point, at: [x, y] } in frame {
                out.extend(point.to_le_bytes());
                [x, y].iter().for_each(|n| out.extend((**n as f32).to_le_bytes()));
            }
        }
        out
    }

    /// `None` = it is broken, or written by another version.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MARK)?;
        let (first, more) = rest.split_first_chunk()?;
        rest = more;
        let mut next = || {
            let (four, more) = rest.split_first_chunk::<4>()?;
            rest = more;
            Some(*four)
        };
        let size = [u32::from_le_bytes(next()?), u32::from_le_bytes(next()?)];
        let mut frames = Vec::new();
        for _ in 0..u32::from_le_bytes(next()?) {
            let mut seen = Vec::new();
            for _ in 0..u32::from_le_bytes(next()?) {
                let point = u32::from_le_bytes(next()?);
                let at = [f32::from_le_bytes(next()?), f32::from_le_bytes(next()?)].map(f64::from);
                seen.push(Seen { point, at });
            }
            frames.push(seen);
        }
        Some(Self { first: i64::from_le_bytes(*first), size, frames })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_comes_back_from_the_disk_and_a_broken_one_does_not() {
        let seen = |point| Seen { point, at: [12.5, 3.25] };
        let all =
            Followed { first: -3, size: [1920, 1080], frames: vec![vec![seen(1), seen(9)], vec![], vec![seen(9)]] };
        let bytes = all.to_bytes();
        assert_eq!(Followed::from_bytes(&bytes).as_ref(), Some(&all));
        assert_eq!(Followed::from_bytes(bytes.get(..bytes.len() - 1).unwrap_or_default()), None);
        assert_eq!(Followed::from_bytes(b"something else"), None);
    }
}
