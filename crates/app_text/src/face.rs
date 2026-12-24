use crate::color_glyph::{ColorPart, color_parts};
use app_project::content::{Font, FontAxis};
use harfrust::{Buffer, Direction, Feature, ShapeOptions, ShaperFont, shape};
use kurbo::BezPath;
use skrifa::font::name::NameId;
use skrifa::font::{Font as FontFile, Source, Variation};
use skrifa::raw::TableProvider;
use skrifa::{DrawMemory, GlyphId, PathSink, ScalerFont, Tag};
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// How many of something are kept before all are let go. They are quick to make again.
const MOST_SETTINGS: usize = 1024;
const MOST_GLYPHS: usize = 4096;
const MOST_RUNS: usize = 1024;

/// A font file that is open, and what it can do.
pub struct Face {
    /// How a project names it.
    pub font: Font,
    /// Codes of what it can switch on: ligatures, old-style numbers ...
    pub features: BTreeSet<Arc<str>>,
    /// The ready-made styles of a variable font: Thin, Bold ...
    pub styles: Vec<NamedStyle>,
    /// Everything here is in shares of the font size.
    pub ascent: f64,
    /// Below the line, as a positive number.
    pub descent: f64,
    pub cap_height: f64,
    pub(crate) units: f64,
    file: FontFile,
    settings: Mutex<HashMap<Setting, Arc<Instance>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedStyle {
    pub name: String,
    /// Tag and value of every axis.
    pub axes: Vec<(String, f64)>,
}

/// Where all axes of a face stand, in the order of the face. In fiftieths: a finer step can not be seen, and letters
/// that look the same share their outline.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Setting(Arc<[i64]>);

const STEPS: f64 = 50.0;

/// Text, which features are on or off, and if it goes from right to left.
type Wanted = (String, Vec<(Arc<str>, bool)>, bool);

/// A face with its axes set.
pub(crate) struct Instance {
    scaler: ScalerFont,
    units: f64,
    glyphs: Mutex<HashMap<u32, Glyph>>,
    runs: Mutex<HashMap<Wanted, Arc<[Cluster]>>>,
}

#[derive(Clone)]
pub(crate) struct Glyph {
    /// In shares of the font size.
    pub advance: f64,
    /// In units of the font, up is up.
    pub outline: Arc<BezPath>,
    /// What is drawn in its place when it has colours of its own.
    pub colors: Arc<[ColorPart]>,
}

/// Glyphs that belong together, for one or more characters.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cluster {
    /// The first byte of what it stands for.
    pub start: usize,
    pub glyphs: Vec<Placed>,
    pub advance: f64,
    /// The font has no picture of it.
    pub missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Placed {
    pub id: u32,
    pub x: f64,
    pub y: f64,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is kept for `key`, or what `make` gives.
pub(crate) fn known<K: Hash + Eq, V: Clone>(
    kept: &Mutex<HashMap<K, V>>,
    most: usize,
    key: K,
    make: impl FnOnce(&K) -> V,
) -> V {
    if let Some(value) = lock(kept).get(&key) {
        return value.clone();
    }
    let value = make(&key);
    let mut kept = lock(kept);
    if kept.len() >= most {
        kept.clear();
    }
    kept.insert(key, value.clone());
    value
}

impl std::fmt::Debug for Instance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Instance").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Face").field(&self.font.key).finish()
    }
}

impl Face {
    /// `None` when it is no font, or a broken one. `index` = which one, in a file with several.
    pub fn open(source: impl Into<Source>, index: u32) -> Option<Self> {
        let file = FontFile::new(source, index)?;
        let name = |id: NameId| -> Option<String> {
            let text: String = file.names().get(id)?.english_or_first()?.name().chars().collect();
            Some(text).filter(|t| !t.trim().is_empty())
        };
        let family = name(NameId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| name(NameId::FAMILY_NAME))?;
        let style = name(NameId::TYPOGRAPHIC_SUBFAMILY_NAME).or_else(|| name(NameId::SUBFAMILY_NAME));
        let axes: Vec<FontAxis> = file
            .axes()
            .iter()
            .map(|a| {
                let tag = a.tag().to_string();
                let [min, default, max] = [a.min_value(), a.default_value(), a.max_value()].map(f64::from);
                FontAxis { name: name(a.name()).unwrap_or_else(|| tag.clone()), tag, min, default, max }
            })
            .collect();
        let styles = file.named_instances().iter().map(|i| NamedStyle {
            name: name(i.subfamily_name()).unwrap_or_default(),
            axes: axes.iter().map(|a| a.tag.clone()).zip(i.user_coords().map(f64::from)).collect(),
        });
        let metrics = file.metrics();
        let units = f64::from(metrics.units_per_em);
        let line = if metrics.use_typo_metrics { metrics.typo_line } else { metrics.hhea_line };
        let line = line.or(metrics.typo_line).map(|l| [l.ascender, l.descender].map(|n| n.to_f64() / units));
        let [ascent, descent] = line.unwrap_or([0.8, -0.2]);
        let features = file.tables().gsub().and_then(|gsub| gsub.feature_list());
        let features =
            features.map(|list| list.feature_records().iter().map(|r| r.feature_tag().to_string().into()).collect());
        Some(Self {
            styles: styles.collect(),
            features: features.unwrap_or_default(),
            ascent,
            descent: -descent,
            cap_height: metrics.cap_height.map_or(0.7, |c| c.to_f64() / units),
            units,
            font: Font {
                style: style.unwrap_or_else(|| "Regular".to_owned()),
                key: name(NameId::POSTSCRIPT_NAME).unwrap_or_else(|| family.replace(' ', "")),
                family,
                axes,
            },
            file,
            settings: Mutex::default(),
        })
    }

    /// `value` gives where an axis stands; what it leaves out stands on the font's default.
    pub fn setting(&self, value: impl Fn(&FontAxis) -> Option<f64>) -> Setting {
        let step = |a: &FontAxis| (value(a).unwrap_or(a.default).max(a.min).min(a.max) * STEPS).round() as i64;
        Setting(self.font.axes.iter().map(step).collect())
    }

    /// The same setting with some axes moved by a share of the way to another value.
    pub(crate) fn moved(&self, from: &Setting, to: &[(String, f64)], share: f64) -> Setting {
        let now = |tag: &str| {
            let i = self.font.axes.iter().position(|a| a.tag == tag)?;
            from.0.get(i).map(|n| *n as f64 / STEPS)
        };
        self.setting(|axis| {
            let now = now(&axis.tag)?;
            let to = to.iter().find(|(tag, _)| *tag == axis.tag).map_or(now, |(_, to)| *to);
            Some(now + (to - now) * share)
        })
    }

    /// The ready-made style these axes make. The optical size follows the letters, so it does not count.
    pub fn style_name(&self, value: impl Fn(&FontAxis) -> Option<f64>) -> Option<&str> {
        let at = |a: &FontAxis| value(a).unwrap_or(a.default);
        let same = |s: &&NamedStyle| {
            let axes = self.font.axes.iter().zip(&s.axes).filter(|(a, _)| a.tag != "opsz");
            axes.into_iter().all(|(a, (_, n))| (at(a) - n).abs() < 0.01)
        };
        self.styles.iter().find(same).map(|s| s.name.as_str())
    }

    pub(crate) fn has(&self, letter: char) -> bool {
        self.file.charmap().map_unicode(letter).is_some()
    }

    pub(crate) fn at(&self, setting: &Setting) -> Arc<Instance> {
        known(&self.settings, MOST_SETTINGS, setting.clone(), |setting| {
            let axes = self.font.axes.iter().zip(setting.0.iter());
            let axes = axes.filter_map(|(a, n)| {
                let tag = Tag::new_checked(a.tag.as_bytes()).ok()?;
                Some(Variation::new(tag, (*n as f64 / STEPS) as f32))
            });
            let file = self.file.instance_builder().variations(axes).build();
            Arc::new(Instance {
                scaler: ScalerFont::force_unhinted(file, None),
                units: self.units,
                glyphs: Mutex::default(),
                runs: Mutex::default(),
            })
        })
    }
}

impl Instance {
    pub(crate) fn glyph(&self, id: u32) -> Glyph {
        known(&self.glyphs, MOST_GLYPHS, id, |id| {
            let font = self.scaler.font();
            let advance = f64::from(font.glyph_metrics().h_advance(GlyphId::new(*id))) / self.units;
            let colors = color_parts(font, *id, |id| self.outline(id)).into();
            Glyph { advance, outline: Arc::new(self.outline(GlyphId::new(*id))), colors }
        })
    }

    /// A glyph that can not be drawn is empty; the rest of the text still shows.
    fn outline(&self, id: GlyphId) -> BezPath {
        let mut sink = Sink::default();
        let drawn = self.scaler.outline(id).map(|o| o.draw(DrawMemory::Scratch, &mut sink));
        if drawn.is_some_and(|d| d.is_err()) { BezPath::new() } else { sink.0 }
    }

    /// Text in one style and one direction as glyphs, in the order it is typed. `features` = on or off.
    pub(crate) fn shape(&self, text: &str, features: &[(Arc<str>, bool)], is_backward: bool) -> Arc<[Cluster]> {
        known(&self.runs, MOST_RUNS, (text.to_owned(), features.to_vec(), is_backward), |(text, features, _)| {
            let wanted = features.iter().filter_map(|(tag, on)| {
                Some(Feature::new(harfrust::Tag::new_checked(tag.as_bytes()).ok()?, u32::from(*on), ..))
            });
            let wanted: Vec<Feature> = wanted.collect();
            let mut buffer = Buffer::new();
            buffer.push_str(text);
            buffer.set_direction(if is_backward { Direction::RightToLeft } else { Direction::LeftToRight });
            buffer.guess_segment_properties();
            if shape(&ShaperFont::new(self.scaler.font()), &mut buffer, ShapeOptions::new().features(&wanted)).is_err()
            {
                return Arc::default();
            }
            let mut out: Vec<Cluster> = Vec::new();
            for (info, at) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
                let em = |n: i32| f64::from(n) / self.units;
                let start = info.cluster as usize;
                if out.last().is_none_or(|c| c.start != start) {
                    out.push(Cluster { start, glyphs: Vec::new(), advance: 0.0, missing: false });
                }
                let Some(cluster) = out.last_mut() else { continue };
                let x = cluster.advance + em(at.x_offset);
                cluster.glyphs.push(Placed { id: info.glyph_id, x, y: em(at.y_offset) });
                cluster.advance += em(at.x_advance);
                cluster.missing |= info.glyph_id == 0;
            }
            if is_backward {
                out.reverse(); // the shaper gives them as they stand
            }
            out.into()
        })
    }
}

#[derive(Default)]
struct Sink(BezPath);

fn at(x: f32, y: f32) -> (f64, f64) {
    (f64::from(x), f64::from(y))
}

impl PathSink for Sink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(at(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(at(x, y));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.0.quad_to(at(cx0, cy0), at(x, y));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.curve_to(at(cx0, cy0), at(cx1, cy1), at(x, y));
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}
