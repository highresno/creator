//! The colours he keeps, in folders, how he likes the colour picker, the fonts he has opened and the easing he keeps. His own, not a part of any project.

use crate::{Brushes, EaseShelf};
use app_color::{Model, Picked, Written, hex};
use app_project::content::Font;
use app_project::{Name, Value};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub type Color = [f64; 4];

const RECENT: usize = 24;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    /// The picker shows the numbers too.
    pub advanced: bool,
    pub model: Model,
    pub written: Written,
    /// The font files he has opened.
    pub font_files: Vec<PathBuf>,
    /// What the next new text begins with: what he chose last.
    pub text_font: Option<Font>,
    pub text_color: Option<Color>,
    /// The same for a new solid and a new shape: each value by its name.
    pub last: BTreeMap<String, Value>,
    pub brushes: Brushes,
    /// His easing, for every project.
    pub eases: EaseShelf,
    /// What he picked last, newest first.
    pub recent: Vec<Color>,
    folders: Vec<Folder>,
    /// The folder that is open.
    open: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub name: Name,
    pub swatches: Vec<Swatch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Swatch {
    /// `Name::Source` = called what its colour is.
    pub name: Name,
    pub color: Color,
}

impl Default for Shelf {
    fn default() -> Self {
        let swatch = |name: Name, rgb: u32, stops: f64| {
            let [_, r, g, b] = rgb.to_be_bytes().map(|x| f64::from(x) / 255.0);
            Swatch { name, color: Picked { stops, ..Picked::of([r, g, b, 1.0], None) }.color() }
        };
        let word = |code: &str| Name::Word(code.into());
        let first = [
            ("paper", 0xF4_F1_EA, 0.0),
            ("ink", 0x1A_1A_1F, 0.0),
            ("violet", 0x6A_4F_D8, 0.0),
            ("ember", 0xFF_8A_3D, 0.0),
            ("deep_sea", 0x2D_5D_7B, 0.0),
            ("mint", 0x3D_D6_A6, 0.0),
            ("amber", 0xF2_B8_4B, 0.0),
            ("signal_red", 0xD9_48_3B, 0.0),
            ("ember_glow", 0xFF_8A_3D, 2.0),
        ];
        let first = first.map(|(code, rgb, stops)| swatch(word(&format!("swatch.{code}")), rgb, stops)).to_vec();
        let greys = [0x00, 0x1A, 0x33, 0x4D, 0x66, 0x80, 0x99, 0xB3, 0xCC, 0xE6, 0xFF];
        let greys = greys.map(|g: u32| swatch(Name::Source, g * 0x01_01_01, 0.0)).to_vec();
        let folders = vec![
            Folder { name: word("swatch_folder.create"), swatches: first },
            Folder { name: word("swatch_folder.greys"), swatches: greys },
        ];
        let (model, written) = (Model::default(), Written::default());
        Self {
            advanced: false,
            model,
            written,
            font_files: Vec::new(),
            text_font: None,
            text_color: None,
            last: BTreeMap::new(),
            brushes: Brushes::default(),
            eases: EaseShelf::default(),
            recent: Vec::new(),
            folders,
            open: 0,
        }
    }
}

impl Shelf {
    /// Read from a file, it may be anything. There is always a folder.
    #[must_use]
    pub fn sound(mut self) -> Self {
        let fine = |c: &Color| c.iter().all(|n| n.is_finite() && *n >= 0.0);
        self.recent.retain(fine);
        self.text_color = self.text_color.filter(fine);
        self.text_font = self.text_font.filter(Font::is_finite);
        self.last.retain(|_, value| value.is_finite());
        self.brushes = self.brushes.sound();
        self.eases = self.eases.sound();
        self.recent.truncate(RECENT);
        self.folders.iter_mut().for_each(|f| f.swatches.retain(|s| fine(&s.color)));
        if self.folders.is_empty() {
            self.folders = Self::default().folders;
        }
        if self.open >= self.folders.len() {
            self.open = 0;
        }
        self
    }

    pub(crate) fn add_font_file(&mut self, file: PathBuf) {
        self.font_files.retain(|f| *f != file);
        self.font_files.push(file);
    }

    pub fn folders(&self) -> &[Folder] {
        &self.folders
    }

    pub fn open(&self) -> usize {
        self.open
    }

    pub fn open_folder(&mut self, at: usize) {
        self.open = at.min(self.folders.len().saturating_sub(1));
    }

    pub fn swatches(&self) -> &[Swatch] {
        self.folders.get(self.open).map_or(&[], |f| &f.swatches)
    }

    pub fn folder(&mut self) -> Option<&mut Folder> {
        self.folders.get_mut(self.open)
    }

    /// He is content with a colour.
    pub fn used(&mut self, color: Color) {
        self.recent.retain(|c| !same(c, &color));
        self.recent.insert(0, color);
        self.brushes = self.brushes.sound();
        self.recent.truncate(RECENT);
    }

    pub fn add_swatch(&mut self, color: Color) {
        if let Some(folder) = self.folder() {
            folder.swatches.push(Swatch { name: Name::Source, color });
        }
    }

    /// The new folder is open, and has the lowest number that is free.
    pub fn add_folder(&mut self) {
        let name = Name::next("swatch_folder", self.folders.iter().map(|f| f.name.first()));
        self.folders.push(Folder { name, swatches: Vec::new() });
        self.open = self.folders.len() - 1;
    }

    /// The open folder with all in it. The last one stays.
    pub fn delete_folder(&mut self) {
        if self.folders.len() > 1 && self.open < self.folders.len() {
            self.folders.remove(self.open);
            self.open = 0;
        }
    }

    /// From the open folder to another one.
    pub fn move_swatch(&mut self, at: usize, to: usize) {
        if to == self.open || to >= self.folders.len() || at >= self.swatches().len() {
            return;
        }
        let moved = self.folder().map(|f| f.swatches.remove(at));
        if let Some(to) = self.folders.get_mut(to) {
            to.swatches.extend(moved);
        }
    }

    /// The numbers of the swatches in the open folder, in their new order.
    pub fn sort_swatches(&mut self, order: &[usize]) {
        let sorted: Vec<_> = order.iter().filter_map(|i| self.swatches().get(*i).cloned()).collect();
        if sorted.len() == self.swatches().len()
            && let Some(folder) = self.folder()
        {
            folder.swatches = sorted;
        }
    }
}

impl Swatch {
    /// What it is called on screen.
    pub fn words(&self) -> String {
        if self.name == Name::Source { hex(Picked::of(self.color, None)) } else { app_labels::name(&self.name, None) }
    }
}

pub fn same(a: &Color, b: &Color) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Color = [1.0, 0.0, 0.0, 1.0];

    #[test]
    fn a_colour_he_uses_again_comes_first_and_only_once() {
        let mut shelf = Shelf::default();
        for color in [RED, [0.0; 4], RED] {
            shelf.used(color);
        }
        assert_eq!(shelf.recent, [RED, [0.0; 4]]);
        (0..40).for_each(|i| shelf.used([f64::from(i) / 40.0, 0.5, 0.0, 1.0]));
        assert_eq!(shelf.recent.len(), RECENT);
    }

    #[test]
    fn folders_get_the_lowest_free_number_and_the_last_one_stays() {
        let mut shelf = Shelf::default();
        shelf.add_folder();
        shelf.add_swatch(RED);
        assert_eq!((shelf.open(), shelf.swatches().len()), (2, 1));
        shelf.move_swatch(0, 1);
        assert_eq!((shelf.swatches().len(), shelf.folders()[1].swatches.len()), (0, 12));
        shelf.add_folder();
        let names: Vec<_> = shelf.folders()[2..].iter().map(|f| f.name.clone()).collect();
        assert_eq!(names, [1, 2].map(|number| Name::Numbered { kind: "swatch_folder".into(), number }));
        (0..9).for_each(|_| shelf.delete_folder());
        assert_eq!(shelf.folders().len(), 1);
    }

    #[test]
    fn a_file_with_nonsense_in_it_does_no_harm() {
        let shelf = Shelf { recent: vec![[f64::NAN; 4], RED], folders: Vec::new(), open: 9, ..Shelf::default() };
        let sound = shelf.sound();
        assert_eq!((sound.recent.len(), sound.open()), (1, 0));
        assert!(!sound.swatches().is_empty());
    }
}
