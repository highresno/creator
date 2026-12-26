//! The building blocks every panel is made of, and the only place that touches egui's own controls. A panel puts these
//! together and never draws a field, a button or a menu itself. The list is in `COMPONENTS.md`.

pub mod board;
mod brand;
pub mod buttons;
pub mod carry;
pub mod cursors;
mod desk;
pub mod dialog;
pub mod fields;
pub mod filter_field;
mod grade;
pub mod grip;
pub mod icons;
pub mod keys;
pub mod landing;
pub mod lines;
pub mod menu;
pub mod menu_rows;
pub mod modal;
pub mod number_box;
pub mod numbers;
pub mod paint;
pub mod panel;
pub mod picker;
pub mod pie;
pub mod pointer;
mod quick_press;
pub mod rename;
pub mod reorder;
pub mod round;
pub mod rows;
pub mod scroll;
pub mod search_box;
pub mod slider;
pub mod small_pictures;
pub mod swatch;
pub mod text_input;
mod thumbs;
pub mod tokens;
pub mod waveform;
pub mod whip;
pub mod window_frame;

pub use brand::brand;
pub use desk::Desk;
pub use egui::epaint::Vertex;
pub use egui::{
    Align, Align2, Area, Color32, Context, CursorIcon, Id, LayerId, Mesh, Order, Painter, PointerButton, Pos2, Rect,
    Response, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureId, Ui, UiBuilder, Vec2, ViewportBuilder, pos2,
    vec2,
};
pub use grade::{After, Asked, Before, Grading, use_tool};
pub use thumbs::{ClosePicture, CloseWish, NodePicture, Thumb, Thumbs, Tones};

/// Fonts, colours of what egui draws by itself, and how fast tooltips come. Once, when the window opens.
pub fn install(ctx: &Context) {
    tokens::install(ctx);
    ctx.add_plugin(quick_press::QuickPress::default());
}
