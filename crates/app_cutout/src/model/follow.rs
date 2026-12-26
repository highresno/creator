//! Finds what he has painted on and follows it from picture to picture, with SAM 2.1. This is the model's own way of
//! remembering: what he painted on, the six pictures before, and a short note about each of the sixteen before.

use super::net::{Block, Given, Net, Runtime};
use crate::fault::CutoutFault;
use crate::pixels::{Photo, Plane};
use half::f16;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// What it sees is always square, however the film is.
const SIDE: usize = 1024;
/// Its answers, a number for each of these.
pub(crate) const COARSE: usize = 256;
const FEATURES: usize = 64 * 64;
/// How many pictures it remembers, and how many notes.
const MEMORIES: usize = 7;
const NOTES: usize = 16;
/// Of the pictures it remembers, no more than this many he has painted on, so there is room for the last ones too.
const PAINTED: usize = 3;
/// The most points it is asked about in one picture.
pub(crate) const POINTS: usize = 24;
const NO_POINT: i32 = -1;

/// A place in the picture, each side from 0 to 1. `false`: it is not a part of what is cut out.
pub(crate) type Point = ([f32; 2], bool);

/// What he painted on a picture: the points the model is asked about, and what is made sure of in its answer.
pub(crate) type Paint<'a> = (&'a [Point], &'a dyn Fn(&mut Plane));

/// What was found in one picture, and all that is needed to go on from it later.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Found {
    /// Above 0 is in, `COARSE` each way.
    pub sure: Vec<f16>,
    note: Vec<f32>,
    /// Above 0: it can be seen in this picture.
    seen: f32,
    painted: bool,
}

impl Found {
    /// He has painted on this very picture.
    pub fn is_painted(&self) -> bool {
        self.painted
    }

    pub fn is_seen(&self) -> bool {
        self.seen > 0.0 && self.sure.iter().any(|v| *v > f16::ZERO)
    }

    /// From now on it counts as if he had painted on this picture, with this put right in it.
    pub fn make_sure(&mut self, force: impl FnOnce(&mut Plane)) {
        let mut plane = self.plane();
        force(&mut plane);
        self.sure = plane.data.iter().map(|v| f16::from_f32(*v)).collect();
        self.painted = true;
        if self.sure.iter().any(|v| *v > f16::ZERO) {
            self.seen = self.seen.max(1.0);
        }
    }

    pub fn plane(&self) -> Plane {
        Plane::new([COARSE, COARSE], self.sure.iter().map(|v| v.to_f32()).collect())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![u8::from(self.painted)];
        out.extend(self.seen.to_le_bytes());
        out.extend(self.note.iter().flat_map(|v| v.to_le_bytes()));
        out.extend(self.sure.iter().flat_map(|v| v.to_le_bytes()));
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (painted, rest) = bytes.split_first()?;
        let (seen, rest) = rest.split_first_chunk::<4>()?;
        let (note, sure) = rest.split_at_checked(256 * 4)?;
        if sure.len() != COARSE * COARSE * 2 {
            return None;
        }
        Some(Self {
            sure: sure.as_chunks().0.iter().map(|b| f16::from_le_bytes(*b)).collect(),
            note: note.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect(),
            seen: f32::from_le_bytes(*seen),
            painted: *painted != 0,
        })
    }
}

#[derive(Deserialize)]
struct Constants {
    image_mean: [f32; 3],
    image_std: [f32; 3],
    memory_temporal_positional_encoding: Vec<Vec<f32>>,
}

/// What it saw in a picture before it was asked anything.
struct Sight {
    fine: Block,
    middle: Block,
    coarse: Block,
    /// The same when there is nothing to remember yet.
    first: Block,
    places: Block,
}

struct Memory {
    /// Not kept of those further back.
    tokens: Option<Block>,
    note: Vec<f32>,
    painted: bool,
}

pub(crate) struct Follower {
    eye: Net,
    hand: Net,
    keep: Net,
    recall: Net,
    when: Net,
    about: Constants,
    /// Where in the picture each token of a memory is: the same for all.
    places: Block,
}

/// What is remembered on the way in one direction. Pictures are counted from where it began, so back in time works the
/// same as forward.
#[derive(Default)]
pub(crate) struct Trail {
    memories: BTreeMap<usize, Memory>,
}

impl Trail {
    /// What has to be known before `step` can be followed.
    pub fn needs(step: usize, painted: &[usize]) -> Vec<usize> {
        let mut out: Vec<usize> = (step.saturating_sub(NOTES - 1)..step).collect();
        out.extend(painted.iter().copied().filter(|p| *p < step));
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The whole picture is remembered of it, not only a note.
    pub fn is_near(before: usize, step: usize) -> bool {
        before + MEMORIES > step
    }

    /// All that is needed of `before` at this step.
    pub fn knows(&self, before: usize, step: usize) -> bool {
        self.memories.get(&before).is_some_and(|m| m.tokens.is_some() || !m.painted && !Self::is_near(before, step))
    }

    /// Those painted on that count at `step`: where it began, and the last ones.
    fn painted(&self, step: usize) -> Vec<usize> {
        let painted = self.memories.range(..step).filter(|(_, m)| m.painted).map(|(at, _)| *at);
        let mut painted: Vec<usize> = painted.collect();
        let extra = painted.len().saturating_sub(PAINTED);
        if extra > 0 {
            painted.drain(1..=extra);
        }
        painted
    }

    /// Which pictures are remembered at `step`, and how long ago each is. 0 is one that was painted on.
    fn pictures(&self, step: usize) -> Vec<(usize, usize)> {
        let painted = self.painted(step);
        let mut out: Vec<_> = painted.iter().map(|at| (*at, 0)).collect();
        let before = (1..MEMORIES).filter_map(|ago| Some((step.checked_sub(ago)?, ago)));
        out.extend(before.filter(|(at, _)| !painted.contains(at) && self.knows(*at, step)));
        out.truncate(MEMORIES);
        out
    }

    /// The same for the notes.
    fn notes(&self, step: usize) -> Vec<(usize, usize)> {
        let painted = self.painted(step);
        let mut out: Vec<_> = painted.iter().map(|at| (*at, step - at)).collect();
        let before = (1..NOTES).filter_map(|ago| Some((step.checked_sub(ago)?, ago)));
        out.extend(before.filter(|(at, _)| !painted.contains(at) && self.memories.contains_key(at)));
        out.truncate(NOTES);
        out
    }

    fn remember(&mut self, step: usize, memory: Memory) {
        self.memories.insert(step, memory);
        self.memories.retain(|at, m| m.painted || at + NOTES > step);
        let far = self.memories.iter_mut().filter(|(at, m)| !m.painted && !Self::is_near(**at, step + 1));
        far.for_each(|(_, m)| m.tokens = None);
    }
}

impl Follower {
    pub fn load(runtime: &Runtime, folder: &Path) -> Result<Self, CutoutFault> {
        let load = |name: &str| runtime.load(&folder.join(name));
        let file = folder.join("constants.json");
        let text = std::fs::read(&file).map_err(|e| CutoutFault::disk(&file, &e))?;
        let about: Constants = serde_json::from_slice(&text).map_err(|e| CutoutFault::Damaged(e.to_string()))?;
        let rows = &about.memory_temporal_positional_encoding;
        if rows.len() != MEMORIES || rows.iter().any(|row| row.len() != 64) {
            return Err(CutoutFault::Damaged(file.display().to_string()));
        }
        Ok(Self {
            eye: load("vision_encoder.onnx")?,
            hand: load("mask_decoder.onnx")?,
            keep: load("memory_encoder.onnx")?,
            recall: load("memory_attention.onnx")?,
            when: load("pointer_tpos.onnx")?,
            about,
            places: Block::zeros([FEATURES, 1, 64]),
        })
    }

    fn look(&mut self, photo: &Photo) -> Result<Sight, CutoutFault> {
        let list = photo.listed([SIDE, SIDE], self.about.image_mean, self.about.image_std);
        let pixels = Block::new([1, 3, SIDE, SIDE], list);
        let wanted = ["feats0", "feats1", "feats2", "feats2_no_mem", "vision_pos_embed"];
        let [fine, middle, coarse, first, places] = self.eye.run(&[("pixel_values", (&pixels).into())], wanted)?;
        Ok(Sight { fine, middle, coarse, first, places })
    }

    /// `step` pictures after the first one. `points` is empty where he has not painted, and `force` says what is sure.
    pub fn follow(
        &mut self,
        trail: &mut Trail,
        step: usize,
        photo: &Photo,
        paint: Option<Paint<'_>>,
    ) -> Result<Found, CutoutFault> {
        let sight = self.look(photo)?;
        let recalled = if step == 0 { sight.first.clone() } else { self.recall(trail, step, &sight)? };
        let mut found = match paint {
            None => self.answer(&sight, &recalled, &[])?,
            Some((points, _)) if step == 0 => self.answer(&sight, &recalled, points)?,
            Some((points, _)) => {
                // Only a part of it may be painted on. What was found without help says where the rest is.
                let before = self.answer(&sight, &recalled, &[])?;
                let mut all = points.to_vec();
                all.extend(heart(&before, points));
                self.answer(&sight, &recalled, &all)?
            }
        };
        if let Some((_, force)) = paint {
            found.make_sure(force);
            found.seen = found.seen.max(1.0);
        }
        self.remember(trail, step, &sight, &found)?;
        Ok(found)
    }

    /// Takes in what was found earlier, as if it had just been followed. Without the picture only a note of it is taken.
    pub fn go_on(
        &mut self,
        trail: &mut Trail,
        step: usize,
        photo: Option<&Photo>,
        found: &Found,
    ) -> Result<(), CutoutFault> {
        let Some(photo) = photo else {
            trail.memories.insert(step, Memory { tokens: None, note: found.note.clone(), painted: found.painted });
            return Ok(());
        };
        let sight = self.look(photo)?;
        self.remember(trail, step, &sight, found)
    }

    fn answer(&mut self, sight: &Sight, recalled: &Block, points: &[Point]) -> Result<Found, CutoutFault> {
        // Empty ones beside real ones give another answer, so there are only as many as there have to be.
        let none = [([0.0; 2], true)];
        let (points, is_none) = if points.is_empty() { (&none[..], true) } else { (points, false) };
        let count = points.len().min(POINTS);
        let places = points.iter().take(count).flat_map(|(at, _)| at.map(|v| v * SIDE as f32)).collect();
        let label = |is_in: bool| if is_none { NO_POINT } else { i32::from(is_in) };
        let labels: Vec<i32> = points.iter().take(count).map(|(_, is_in)| label(*is_in)).collect();
        let places = Block::new([1, 1, count, 2], places);
        let given = [
            ("feats0", (&sight.fine).into()),
            ("feats1", (&sight.middle).into()),
            ("feats2_cond", recalled.into()),
            ("input_points", (&places).into()),
            ("input_labels", Given::Labels(&[1, 1, count], &labels)),
        ];
        let [mask, seen, note] = self.hand.run(&given, ["low_res_mask", "object_score_logits", "object_pointer"])?;
        Ok(Found {
            sure: mask.data.iter().map(|v| f16::from_f32(*v)).collect(),
            note: note.data,
            seen: seen.data.first().copied().unwrap_or_default(),
            painted: false,
        })
    }

    fn remember(&mut self, trail: &mut Trail, step: usize, sight: &Sight, found: &Found) -> Result<(), CutoutFault> {
        let large = found.plane().resized([SIDE, SIDE]);
        let large = Block::new([1, 1, SIDE, SIDE], large.data);
        let seen = Block::new([1, 1], vec![found.seen]);
        let sharp = Block::new([], vec![f32::from(u8::from(found.painted))]);
        let given = [
            ("feats2", (&sight.coarse).into()),
            ("high_res_mask", (&large).into()),
            ("object_score_logits", (&seen).into()),
            ("binarize", (&sharp).into()),
        ];
        let [tokens, places] = self.keep.run(&given, ["memory_tokens", "memory_pos"])?;
        self.places = places;
        trail.remember(step, Memory { tokens: Some(tokens), note: found.note.clone(), painted: found.painted });
        Ok(())
    }

    fn recall(&mut self, trail: &Trail, step: usize, sight: &Sight) -> Result<Block, CutoutFault> {
        let (pictures, notes) = (trail.pictures(step), trail.notes(step));
        let (mut tokens, mut places) = (Vec::new(), Vec::new());
        // The model takes a set number. While there are fewer, the first one stands in for the rest.
        for (at, ago) in padded(&pictures, MEMORIES) {
            let Some(memory) = trail.memories.get(&at).and_then(|m| m.tokens.as_ref()) else { continue };
            tokens.extend_from_slice(&memory.data);
            let row = if ago == 0 { MEMORIES } else { ago } - 1;
            let when = &self.about.memory_temporal_positional_encoding[row];
            let place = self
                .places
                .data
                .as_chunks::<64>()
                .0
                .iter()
                .flat_map(|place| place.iter().zip(when).map(|(a, b)| a + b));
            places.extend(place);
        }
        let notes = padded(&notes, NOTES);
        let ago = notes.iter().map(|(_, ago)| *ago as f32 / (NOTES - 1) as f32).collect();
        let ago = Block::new([NOTES], ago);
        let [when] = self.when.run(&[("normalized_diffs", (&ago).into())], ["pointer_pos"])?;
        for ((at, _), when) in notes.iter().zip(when.data.as_chunks::<64>().0) {
            let Some(memory) = trail.memories.get(at) else { continue };
            tokens.extend_from_slice(&memory.note);
            (0..4).for_each(|_| places.extend_from_slice(when));
        }
        let count = MEMORIES * FEATURES + NOTES * 4;
        if tokens.len() != count * 64 || places.len() != count * 64 {
            return Err(CutoutFault::Damaged("there is nothing to remember".to_owned()));
        }
        let (tokens, places) = (Block::new([count, 1, 64], tokens), Block::new([count, 1, 64], places));
        let (now, now_places) = (sight.coarse.places_first(), sight.places.places_first());
        let given = [
            ("current_vision_features", (&now).into()),
            ("current_vision_position_embeddings", (&now_places).into()),
            ("memory", (&tokens).into()),
            ("memory_pos", (&places).into()),
        ];
        let [recalled] = self.recall.run(&given, ["conditioned_feats"])?;
        Ok(recalled)
    }
}

fn padded(list: &[(usize, usize)], count: usize) -> Vec<(usize, usize)> {
    let first = list.first().copied();
    list.iter().copied().chain(first.into_iter().cycle()).take(count).collect()
}

/// A few places well inside what was found, away from what he has painted out.
fn heart(found: &Found, points: &[Point]) -> Vec<Point> {
    let plane = found.plane();
    let mut deep = plane.distance(|v| v <= 0.0);
    // The edge of the picture is not an edge of the thing, but a point there says little.
    let place = |at: usize| [(at % COARSE) as f32 + 0.5, (at / COARSE) as f32 + 0.5].map(|v| v / COARSE as f32);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let out: Vec<_> = points.iter().filter(|(_, is_in)| !is_in).map(|(at, _)| *at).collect();
    for (at, depth) in deep.data.iter_mut().enumerate() {
        if out.iter().any(|o| near(*o, place(at)) < 0.08) {
            *depth = 0.0;
        }
    }
    let mut hearts: Vec<Point> = Vec::new();
    while hearts.len() < 3 && points.len() + hearts.len() < POINTS {
        let best = deep.data.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
        let Some((at, depth)) = best.filter(|(_, depth)| **depth >= 2.0 && **depth < 1e6) else { break };
        let (middle, reach) = (place(at), (2.0 * depth / COARSE as f32).max(0.06));
        hearts.push((middle, true));
        for (at, depth) in deep.data.iter_mut().enumerate() {
            if near(middle, place(at)) < reach {
                *depth = 0.0;
            }
        }
    }
    hearts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trail(steps: impl IntoIterator<Item = usize>, painted: &[usize]) -> Trail {
        let mut trail = Trail::default();
        for step in steps {
            let memory = Memory { tokens: Some(Block::default()), note: vec![], painted: painted.contains(&step) };
            trail.remember(step, memory);
        }
        trail
    }

    #[test]
    fn it_remembers_what_was_painted_on_and_the_last_six() {
        let trail = trail(0..40, &[0, 5, 12, 20]);
        assert_eq!(trail.painted(40), [0, 12, 20]);
        let ago = [(0, 0), (12, 0), (20, 0), (39, 1), (38, 2), (37, 3), (36, 4)];
        assert_eq!(trail.pictures(40), ago);
        assert_eq!(trail.notes(40)[..4], [(0, 40), (12, 28), (20, 20), (39, 1)]);
        assert_eq!(trail.notes(40).len(), 16);
    }

    #[test]
    fn what_is_needed_to_go_on_is_what_is_remembered() {
        for step in [1, 3, 9, 40] {
            let all = trail(0..step, &[0, 5]);
            let needs = Trail::needs(step, &[0, 5]);
            let some = trail(needs.iter().copied(), &[0, 5]);
            assert_eq!((all.pictures(step), all.notes(step)), (some.pictures(step), some.notes(step)));
        }
    }

    #[test]
    fn what_was_found_is_the_same_after_it_was_put_away() {
        let sure = (0..COARSE * COARSE).map(|n| f16::from_f32(n as f32 / 100.0 - 30.0)).collect();
        let found = Found { sure, note: (0..256).map(|n| n as f32).collect(), seen: 3.5, painted: true };
        assert_eq!(Found::from_bytes(&found.to_bytes()), Some(found.clone()));
        assert_eq!(Found::from_bytes(&found.to_bytes()[1..]), None);
        assert!(found.is_seen());
    }

    #[test]
    fn the_heart_is_inside_and_not_where_he_painted_out() {
        let inside = |at: usize| at % COARSE < 128 && (40..200).contains(&(at / COARSE));
        let sure = (0..COARSE * COARSE).map(|at| f16::from_f32(if inside(at) { 5.0 } else { -5.0 })).collect();
        let found = Found { sure, note: vec![], seen: 1.0, painted: false };
        let hearts = heart(&found, &[([0.25, 0.45], false)]);
        assert!(!hearts.is_empty());
        for (at, is_in) in hearts {
            assert!(is_in && at[0] < 0.5 && (at[0] - 0.25).hypot(at[1] - 0.45) >= 0.08);
        }
    }
}
