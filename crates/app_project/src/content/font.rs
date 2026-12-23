use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Which font, never the file itself. It also says what the font can do, so a project keeps every value of a font that
/// is not on this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Font {
    pub family: String,
    pub style: String,
    /// The name fonts are told apart by (the PostScript name).
    pub key: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub axes: Vec<FontAxis>,
}

/// Something a variable font can change by a number: weight, width, slant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontAxis {
    /// Four characters, from the font.
    pub tag: String,
    /// What the font calls it. Known tags have a word in `app_labels` (`axis.<tag>`).
    pub name: String,
    pub min: f64,
    pub default: f64,
    pub max: f64,
}

impl Font {
    /// The one that is part of the app, so there is always a font.
    pub fn built_in() -> Self {
        let axis = |tag: &str, name: &str, min, default, max| FontAxis {
            tag: tag.to_owned(),
            name: name.to_owned(),
            min,
            default,
            max,
        };
        Self {
            family: "Google Sans Flex".to_owned(),
            style: "Regular".to_owned(),
            key: "GoogleSansFlex-Regular".to_owned(),
            axes: AXES.iter().map(|(tag, name, [min, default, max])| axis(tag, name, *min, *default, *max)).collect(),
        }
    }

    pub fn axis(&self, tag: &str) -> Option<&FontAxis> {
        self.axes.iter().find(|a| a.tag == tag)
    }

    pub fn is_finite(&self) -> bool {
        self.axes.iter().all(|a| a.min.is_finite() && a.max.is_finite() && a.min <= a.default && a.default <= a.max)
    }
}

/// A test in `app_text` compares these with the font file.
const AXES: &[(&str, &str, [f64; 3])] = &[
    ("opsz", "Optical Size", [1.0, 18.0, 144.0]),
    ("wdth", "Width", [25.0, 100.0, 151.0]),
    ("wght", "Weight", [1.0, 400.0, 1000.0]),
    ("ROND", "Roundness", [0.0, 0.0, 100.0]),
    ("slnt", "Slant", [-10.0, 0.0, 0.0]),
];

/// Codes such as the features of a font: "tnum", "ss01". Sorted, each once.
pub type Tags = Arc<[Arc<str>]>;

/// Four plain characters each.
pub(crate) fn tags_are_fine(tags: &[Arc<str>]) -> bool {
    let fine = |t: &Arc<str>| t.len() == 4 && t.bytes().all(|b| b.is_ascii_graphic());
    tags.iter().all(fine) && tags.iter().zip(tags.iter().skip(1)).all(|(a, b)| a < b)
}
