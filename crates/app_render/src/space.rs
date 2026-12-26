//! Layers that stand in space: the nearest lies on top, and two that go through each other are cut where they meet.

use crate::compose::{Board, Laying, Ready, Stage, matrix_rows};
use crate::content::Content;
use crate::passes::{Onto, ROWS, shader};
use crate::recorded::Texture;
use crate::sorting::{Cut, Piece, Sheet, sorted};
use app_geom::Mat3;
use app_geom::space::{Space, View};
use app_project::{Comp, Focus, Layer, Moment};

/// Where a texel is looked at when something is cut in it. No two on the same line across or down, so a line that lies
/// nearly straight is as smooth as any other.
const PARTS_OF_A_TEXEL: [[f64; 2]; 4] = [[-0.125, -0.375], [0.375, -0.125], [0.125, 0.375], [-0.375, 0.125]];
/// The rows `layer.wgsl` has left for lines.
const MOST_CUTS: usize = ROWS - 7;
/// A blur with a smaller radius than this, in pixels of the layer, is not seen.
const SMALLEST_BLUR: f64 = 0.3;

/// A layer that is ready, and the way from texels to the layer's own pixels.
struct Standing {
    ready: Ready,
    sheet: Sheet,
    to_layer: [[f64; 4]; 3],
}

impl Stage<'_> {
    /// Lays on layers in space that lie next to each other in the timeline.
    pub(crate) fn stand(&mut self, (comp, layers, moment): (&Comp, &[&Layer], Moment), board: &Board<'_>) {
        if layers.is_empty() {
            return;
        }
        let (view, focus) = match self.free_look() {
            Some(free) => (free.view, None),
            None => (self.eval.view(comp, moment), self.eval.focus(comp, moment)),
        };
        let looks = (comp, moment, &view, focus.as_ref());
        let standing: Vec<_> = layers.iter().filter_map(|layer| self.standing(layer, looks, board)).collect();
        let sheets: Vec<_> = standing.iter().map(|s| s.sheet).collect();
        let pieces = sorted(&sheets, &view);
        let is_cut = |p: &Piece| !p.cuts.is_empty();
        // Only what lies between the first and the last that is cut has to be drawn part by part.
        let (first, after) = match (pieces.iter().position(is_cut), pieces.iter().rposition(is_cut)) {
            (Some(first), Some(last)) => (first, last + 1),
            _ => (pieces.len(), pieces.len()),
        };
        let (far, rest) = pieces.split_at(first);
        let (among, near) = rest.split_at(after - first);
        self.put_pieces(&standing, far, [0.0; 2], board.target);
        self.put_among(standing, among, near, board.target);
    }

    fn standing(
        &mut self,
        layer: &Layer,
        (comp, moment, view, focus): (&Comp, Moment, &View, Option<&Focus>),
        board: &Board<'_>,
    ) -> Option<Standing> {
        let opacity = self.opacity(comp, layer, moment);
        if opacity <= 0.0 {
            return None;
        }
        let place = self.eval.space(layer.id, moment);
        let to_comp = view.matrix(&place);
        let to_texels = board.from_comp.after(&to_comp);
        let to_layer = matrix_rows(&to_texels.inverse()?);
        let laying = Laying { to_texels, opacity, blend: self.blend(layer, moment) };
        let [w, h] = self.layer_size(comp, layer, moment);
        let middle = [w / 2.0, h / 2.0];
        let blur = focus.map_or(0.0, |focus| blur_of(focus, view, (&place, &to_comp), middle));
        let ready = self.ready((comp, layer, moment), laying, blur, board.target)?;
        let area = match &ready.content {
            Content::Outlines(outlines) => {
                let ink = outlines.ink;
                [ink.x0, ink.y0, ink.x1, ink.y1]
            }
            _ => ready.area,
        };
        Some(Standing { ready, sheet: Sheet { place, area }, to_layer })
    }

    /// The pieces between which something is cut, and what lies in front of them.
    ///
    /// A cut that was smooth by itself would let what is behind shine through in the seam. So everything is laid on with
    /// hard cuts, four times with the texels moved a little, and the average is what is seen.
    fn put_among(&mut self, mut standing: Vec<Standing>, among: &[Piece], near: &[Piece], target: &Texture) {
        if !among.is_empty() {
            for (_, one) in standing.iter_mut().enumerate().filter(|(i, _)| among.iter().any(|p| p.sheet == *i)) {
                // Outlines are drawn once and not for each part.
                if let Content::Outlines(outlines) = &one.ready.content
                    && let Some(drawn) = self.drawn_as_seen(outlines, &one.ready.laying, target)
                {
                    one.ready = drawn;
                }
            }
            let [w, h] = target.size();
            let parts = PARTS_OF_A_TEXEL.map(|moved| {
                let part = self.passes.room([w, h]);
                self.passes.copy_area(target, &part, [0, 0, w, h]);
                self.put_pieces(&standing, among, moved, &part);
                part
            });
            self.passes.draw(shader!("average"), &[], &parts.each_ref().map(|p| &**p), Onto::Nothing, target);
        }
        self.put_pieces(&standing, near, [0.0; 2], target);
    }

    fn put_pieces(&mut self, standing: &[Standing], pieces: &[Piece], moved: [f64; 2], target: &Texture) {
        for piece in pieces {
            let Some(Standing { ready, to_layer, .. }) = standing.get(piece.sheet) else { continue };
            let cuts: Vec<_> = piece.cuts.iter().take(MOST_CUTS).map(|cut| cut_row(cut, to_layer, moved)).collect();
            self.lay_ready(ready, &cuts, target);
        }
    }
}

/// The line as texels see it, and the side that is kept. Both sides get the same numbers, so they meet exactly.
fn cut_row(cut: &Cut, [across, down, away]: &[[f64; 4]; 3], [right, below]: [f64; 2]) -> [f64; 4] {
    let [a, b, c] = cut.line;
    let sum = |i: usize| {
        let of = |row: &[f64; 4]| row.get(i).copied().unwrap_or(0.0);
        a * of(across) + b * of(down) + c * of(away)
    };
    let (x, y, far) = (sum(0), sum(1), sum(2));
    let size = x.abs().max(y.abs()).max(1e-30);
    let side = if cut.is_above { 1.0 } else { -1.0 };
    [x / size, y / size, (far + x * right + y * below) / size, side]
}

/// In pixels of the layer, from how far away its middle is.
fn blur_of(focus: &Focus, view: &View, (place, to_comp): (&Space, &Mat3), middle: [f64; 2]) -> f64 {
    let [x, y] = middle;
    if to_comp.depth(middle) < app_geom::NEAREST {
        return 0.0;
    }
    let radius = focus.blur_at(view.depth(place.point([x, y, 0.0]))) / to_comp.grows_at(middle).max(1e-9);
    if radius < SMALLEST_BLUR { 0.0 } else { radius.min(2000.0) }
}
