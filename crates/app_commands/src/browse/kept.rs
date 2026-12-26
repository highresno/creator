//! What the window for files remembers, in every project.

use app_browse::{SortBy, add, moved, same};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// So many folders are under Last used.
pub const LAST_USED: usize = 5;
/// So many folders have a view of their own. The one that was set first is forgotten first.
const VIEWS: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrowseKept {
    /// Pinned for all projects.
    pub pins: Vec<PathBuf>,
    /// The folders he chose something in, the last one first.
    pub last: Vec<PathBuf>,
    /// The code name of a `SortBy`.
    pub sort: String,
    pub down: bool,
    /// Folders he has seen as small pictures (`true`) or as a list.
    views: Vec<(PathBuf, bool)>,
    /// How wide a small picture is at least.
    pub tile: f32,
    pub side_width: f32,
    pub shows_side: bool,
    /// Where the window stood.
    pub window_at: Option<[f32; 2]>,
}

impl Default for BrowseKept {
    fn default() -> Self {
        Self {
            pins: Vec::new(),
            last: Vec::new(),
            sort: SortBy::Name.code().to_owned(),
            down: false,
            views: Vec::new(),
            tile: Self::TILES[1],
            side_width: 188.0,
            shows_side: true,
            window_at: None,
        }
    }
}

impl BrowseKept {
    /// Small, medium and large.
    pub const TILES: [f32; 3] = [96.0, 132.0, 200.0];
    pub const TILE: [f32; 2] = [72.0, 360.0];

    /// Read from a file, it may be anything.
    #[must_use]
    pub fn sound(mut self) -> Self {
        let fine = |n: f32, [least, most]: [f32; 2], new: f32| if n.is_finite() { n.clamp(least, most) } else { new };
        self.tile = fine(self.tile, Self::TILE, Self::TILES[1]);
        self.side_width = fine(self.side_width, [140.0, 420.0], 188.0);
        self.window_at = self.window_at.filter(|at| at.iter().all(|n| n.is_finite()));
        self.last.truncate(LAST_USED);
        self
    }

    /// To write down, with where the window stands now.
    #[must_use]
    pub fn in_window(&self, at: Option<[f32; 2]>) -> Self {
        Self { window_at: at, ..self.clone() }
    }

    pub fn sort_by(&self) -> SortBy {
        SortBy::ALL.into_iter().find(|by| by.code() == self.sort).unwrap_or_default()
    }

    pub(super) fn used(&mut self, folder: &Path) {
        add(&mut self.last, folder, LAST_USED);
    }

    pub fn forget_used(&mut self, folder: &Path) {
        self.last.retain(|f| !same(f, folder));
    }

    pub(super) fn view_of(&self, folder: &Path) -> Option<bool> {
        self.views.iter().find(|(f, _)| same(f, folder)).map(|(_, pictures)| *pictures)
    }

    pub(super) fn set_view(&mut self, folder: &Path, pictures: bool) {
        self.views.retain(|(f, _)| !same(f, folder));
        self.views.insert(0, (folder.to_path_buf(), pictures));
        self.views.truncate(VIEWS);
    }

    /// Folders are now somewhere else.
    pub(super) fn follow(&mut self, moves: &[(PathBuf, PathBuf)]) {
        let views = self.views.iter_mut().map(|(folder, _)| folder);
        for folder in self.pins.iter_mut().chain(&mut self.last).chain(views) {
            if let Some(there) = moved(folder, moves) {
                *folder = there;
            }
        }
    }
}
