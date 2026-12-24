//! Finds a place for the coverage of every mark on one large sheet, so hundreds of letters need two passes and not two
//! each. What does not fit goes on the next sheet; the order is kept.

use super::list::{Cover, Mark};

/// 128 MB of coverage.
const MOST_TEXELS: u64 = 32 << 20;

/// Marks that follow each other and share a sheet.
#[derive(Debug, PartialEq)]
pub(super) struct Sheet {
    pub marks: std::ops::Range<usize>,
    pub size: [u32; 2],
    /// The corner of each mark's room.
    pub corners: Vec<[u32; 2]>,
}

/// What a mark needs on the sheet.
pub(super) fn room(mark: &Mark) -> [u32; 2] {
    if matches!(mark.cover, Cover::All) {
        return [0, 0];
    }
    [mark.room.width(), mark.room.height()].map(|n| (n * mark.detail).round() as u32)
}

pub(super) fn sheets(rooms: &[[u32; 2]], longest: u32) -> Vec<Sheet> {
    let mut out = Vec::new();
    let mut start = 0;
    while start < rooms.len() {
        let mut take = rooms.len() - start;
        loop {
            let these = rooms.get(start..start + take).unwrap_or_default();
            // One mark always gets its sheet: it is never larger than the picture, which the card can hold.
            if let Some((size, corners)) = pack(these, longest, take == 1) {
                out.push(Sheet { marks: start..start + take, size, corners });
                start += take;
                break;
            }
            take = take.div_ceil(2).min(take - 1);
        }
    }
    out
}

/// In rows, the highest first.
fn pack(rooms: &[[u32; 2]], longest: u32, always: bool) -> Option<([u32; 2], Vec<[u32; 2]>)> {
    let area: u64 = rooms.iter().map(|[w, h]| u64::from(*w) * u64::from(*h)).sum();
    if area > MOST_TEXELS && !always {
        return None;
    }
    let widest = rooms.iter().map(|[w, _]| *w).max().unwrap_or(1);
    let square = (area as f64 * 1.2).sqrt() as u32;
    let width = square.max(widest).max(1).next_power_of_two().min(longest).max(widest);
    let mut order: Vec<usize> = (0..rooms.len()).collect();
    order.sort_by_key(|i| std::cmp::Reverse(rooms.get(*i).map(|[_, h]| *h)));
    let mut corners = vec![[0, 0]; rooms.len()];
    let (mut x, mut y, mut row) = (0, 0, 0);
    for i in order {
        let (Some([w, h]), Some(corner)) = (rooms.get(i), corners.get_mut(i)) else { continue };
        if x + w > width {
            (x, y, row) = (0, y + row, 0);
        }
        *corner = [x, y];
        x += w;
        row = row.max(*h);
    }
    let height = y + row;
    let height = if height <= longest { height.max(1).next_power_of_two().min(longest) } else { height };
    (height <= longest || always).then_some(([width, height], corners))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_overlaps_and_all_is_inside() {
        let rooms: Vec<[u32; 2]> = (0..200).map(|i| [1 + i * 7 % 90, 1 + i * 13 % 70]).collect();
        let sheets = sheets(&rooms, 256);
        assert!(sheets.len() > 1);
        assert_eq!(sheets.iter().map(|s| s.marks.len()).sum::<usize>(), rooms.len());
        for sheet in &sheets {
            assert!(sheet.size.iter().all(|n| *n <= 256));
            let mut used = vec![false; (sheet.size[0] * sheet.size[1]) as usize];
            for ([x, y], [w, h]) in sheet.corners.iter().zip(&rooms[sheet.marks.clone()]) {
                assert!(x + w <= sheet.size[0] && y + h <= sheet.size[1]);
                for spot in (*y..y + h).flat_map(|y| (*x..x + w).map(move |x| (y * sheet.size[0] + x) as usize)) {
                    assert!(!std::mem::replace(&mut used[spot], true));
                }
            }
        }
    }

    #[test]
    fn one_that_is_larger_than_all_limits_gets_a_sheet() {
        assert_eq!(sheets(&[[16_000, 9_000], [5, 5]], 16_384).len(), 2);
    }
}
