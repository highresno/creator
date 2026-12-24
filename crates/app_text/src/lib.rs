//! Text: which fonts there are, where every letter stands, what moves the letters, and what to draw.
//!
//! A text layer's values say all about it. Each part of the text may have its own style (`StyledText`), and text
//! animators (`Family::Animator`) change the letters before the layer has a picture. The order is always: style, shaping,
//! lines, animators, outlines.

mod animate;
mod caret;
mod change;
mod color_glyph;
mod edit;
mod face;
mod fonts;
mod layout;
mod lines;
mod picture;
mod style;
mod timing;
mod units;

pub use caret::{Caret, caret, index_at, line_range, marked_areas, paragraph_at, step_from, word_at};
pub use change::{add_change, changes, does_change, remove_change};
pub use edit::{replace, set_style, style_value};
pub use face::{Face, NamedStyle, Setting};
pub use fonts::{FontStyle, Fonts};
pub use layout::{Layout, Letter, Line, layout};
pub use picture::{Measuring, TextPicture, text_picture};
pub use style::{Align, LetterCase, LetterStyle, Paragraph, Script, TextBox, TextValues, text_values};
pub use units::{Unit, UnitBox, unit_boxes};
