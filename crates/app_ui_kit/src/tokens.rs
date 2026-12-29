//! THE ONLY PLACE with raw colours, sizes, corners and fonts, named for what they are FOR. The values are the
//! prototype's (`shared/tokens.css` there). Change one here and it changes everywhere. Dark only, no shadows.

mod accents;
mod labels;
mod surfaces;

pub use accents::*;
use app_color::Picked;
use egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke, Style};
pub use labels::label_of;
use std::sync::Arc;
pub use surfaces::*;

const fn grey(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

// ---------- greys ----------
/// The edge of a control, and of the panel under the pointer.
pub const BORDER_CONTROL: Color32 = grey(0x78_78_7E);
pub const TEXT: Color32 = grey(0xEE_EE_F2);
pub const TEXT_MUTED: Color32 = grey(0x96_96_A2);

// ---------- colours with a meaning ----------
/// Keyframes, and a value that has one here.
pub const KEY: Color32 = grey(0xE8_C5_47);
/// Auto keying is on.
pub const RECORD: Color32 = grey(0xD9_53_4F);
/// The line at 0 seconds.
pub const ZERO_LINE: Color32 = RECORD;
/// A value that follows another one.
pub const DRIVER: Color32 = grey(0x7A_62_C9);
pub const DANGER: Color32 = grey(0xFF_8F_66);
/// A wire that carries a finished film.
pub const WIRE_FILE: Color32 = grey(0xEE_8A_4A);
/// What he has put right by hand.
pub const FIX: Color32 = WIRE_FILE;
/// Label colours by code name, for clips, tracks, markers, nodes and media.
pub const LABELS: [(&str, Color32); 8] = [
    ("red", grey(0xE5_60_5C)),
    ("orange", grey(0xEE_8A_4A)),
    ("yellow", grey(0xE3_C0_4D)),
    ("green", grey(0x5F_BF_72)),
    ("cyan", grey(0x4C_C3_C9)),
    ("blue", grey(0x5E_8F_E6)),
    ("violet", grey(0x9B_7F_E8)),
    ("pink", grey(0xE0_7A_B8)),
];
/// The knob of a slider in the settings.
pub const SLIDER_KNOB: f32 = 12.0;

// ---------- the picture ----------
pub const CHECKER_SIZE: f32 = 8.0;
/// Lines over a part of a clip that has nothing to show, and what is under them.
pub const HATCH: Color32 = Color32::from_rgba_premultiplied(64, 64, 68, 72);
pub const HATCH_DIM: Color32 = Color32::from_rgba_premultiplied(4, 4, 5, 110);
pub const HATCH_STEP: f32 = 6.0;
/// Over an area that will be gone.
pub const SCRIM: Color32 = Color32::from_rgba_premultiplied(4, 4, 5, 95);
/// Time outside the comp.
pub const DIM: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 115);
/// Between the pixels of the picture, seen from very near.
pub const PIXEL_EDGE: [Color32; 2] =
    [Color32::from_rgba_premultiplied(0, 0, 0, 56), Color32::from_rgba_premultiplied(56, 56, 56, 56)];
/// The dark edge under lines on the picture, so they are seen on anything.
pub const HALO: Color32 = Color32::from_rgba_premultiplied(0, 0, 0, 140);
/// Lines over the picture that are not chosen: composition guides, handles.
pub const OVERLAY_LINE: Color32 = Color32::from_rgba_premultiplied(230, 230, 230, 230);
/// The box beside the pointer with the tool in it.
pub const TOOL_BOX: Color32 = grey(0x26_26_2C);
pub const TOOL_INK: Color32 = grey(0x11_11_11);
pub const TOOL_EDGE: Color32 = grey(0x9A_9A_A6);
/// The one pointer: white with a dark edge, and the signs that take its place over handles.
pub const POINTER: [Color32; 2] = [Color32::WHITE, TOOL_INK];
/// The hairline in a swatch, so dark colours are seen on dark.
pub const SWATCH_EDGE: Color32 = Color32::from_rgba_premultiplied(41, 41, 41, 41);

// ---------- strengths ----------
pub const KEY_HERE_FILL: f32 = 0.30;
pub const KEY_FILL: f32 = 0.12;
/// On a value that others follow.
pub const DRIVER_DOT: f32 = 5.0;
/// The dot beside a value that is set by who shows the comp: its radius.
pub const EXPOSED: f32 = 2.0;
pub const DRIVER_FILL: f32 = 0.45;
pub const DISABLED: f32 = 0.45;
/// A field that a wire decides about.
pub const WIRED: f32 = 0.6;
/// A field the picked layers do not agree about.
pub const MIXED: f32 = 0.6;
pub const TINT: f32 = 0.14;
pub const TINT_EDGE: f32 = 0.45;
pub const TINT_HOVER: f32 = 0.26;
/// A selected clip, and the head of its track.
pub const CLIP_SELECTED_FILL: f32 = 0.45;
pub const TRACK_SELECTED_FILL: f32 = 0.28;
pub const EMPTY_LINE: f32 = 0.35;
/// Where something will land.
pub const LANDING: f32 = 0.05;
pub const HOVER_LINE: f32 = 0.6;
/// The outline of a layer outside the picture.
pub const FAR_OUT: f32 = 0.6;

// ---------- spacing and sizes ----------
pub const SPACE_1: f32 = 4.0;
pub const SPACE_2: f32 = 8.0;
pub const SPACE_3: f32 = 12.0;
pub const SPACE_4: f32 = 16.0;
pub const SPACE_6: f32 = 24.0;
pub const HAIRLINE: f32 = 1.0;
/// A field, a menu row, the head of a panel.
pub const CONTROL: f32 = 28.0;
pub const CONTROL_SMALL: f32 = 24.0;
/// A button inside a row.
pub const CONTROL_TINY: f32 = 20.0;
/// The small picture of a mask beside an effect.
pub const MASK_PICTURE: f32 = 18.0;
/// A large button; a row in Properties.
pub const TILE: f32 = 32.0;
/// A row with a value of an effect, a shape or an animator.
pub const PART_ROW: f32 = 34.0;
pub const PART_HEADING: f32 = 28.0;
/// Over the first of some rows that belong together.
pub const APART: f32 = 14.0;
pub const ICON: f32 = 16.0;
pub const ICON_LARGE: f32 = 18.0;
pub const ICON_SMALL: f32 = 14.0;
/// The cross on a tab.
pub const ICON_CLOSE: f32 = 12.0;
/// The cross on a chip.
pub const ICON_CROSS: f32 = 10.0;
/// Nothing is here: one large quiet icon.
pub const ICON_EMPTY: f32 = 48.0;
pub const TOP_BAR: f32 = 40.0;
pub const AREA_GAP: f32 = 4.0;
/// Width and height no panel goes under.
pub const AREA_LEAST: [f32; 2] = [160.0, 84.0];
/// The corner of a panel: drag in = split, out = join.
pub const AREA_CORNER: f32 = 14.0;
/// From here an edge jumps to where it fits.
pub const AREA_SNAP: f32 = 14.0;
/// The widest a comp's tab gets.
pub const TAB_MAX: f32 = 220.0;
pub const PANEL_TAB_MAX: f32 = 180.0;
/// The widest one of the modes gets on the top bar.
pub const MODE_TAB_MAX: f32 = 96.0;
pub const TAB: f32 = 26.0;
pub const FIELD_WIDTH: f32 = 64.0;
/// What a name of a value keeps when the numbers beside it are long.
pub const NAME_LEAST: f32 = 56.0;
/// The number boxes under a curve or a gradient.
pub const BOX_WIDTH: f32 = 40.0;
/// A point on a curve, and how near a press must be to be on it.
pub const POINT: f32 = 8.0;
pub const POINT_REACH: f32 = 8.0;
/// The strip of a gradient, and a stop under it.
pub const RAMP: f32 = 20.0;
pub const STOP: f32 = 12.0;
/// The curves of the colours that are not picked.
pub const OTHER_LINE: f32 = 0.35;
/// How much is left of what goes when he lets go of it.
pub const GOING: f32 = 0.3;
/// What opens under a small picture of a curve or a gradient.
pub const UNFOLDED: f32 = 240.0;
/// A field in a menu.
/// How high a small plate with words is.
pub const TAG: f32 = 20.0;
pub const MENU_FIELD: f32 = 4.0 * CONTROL;
pub const SWITCH: [f32; 2] = [32.0, 18.0];
pub const SWITCH_KNOB: f32 = 12.0;
pub const SWATCH: [f32; 2] = [28.0, 16.0];
/// So much of the title of a window over the panels always stays on screen.
pub const DIALOG_GRIP: f32 = 80.0;
/// The line that shows how far something has come.
pub const PROGRESS: f32 = 4.0;
/// A key on the keyboard in the settings, at most.
pub const KEY_CAP: f32 = 44.0;
/// Of its rows: the sheet is 200 wide, its edge included.
pub const MENU_MIN_WIDTH: f32 = 200.0 - 2.0 * SPACE_1;
/// The head of the comp in Properties.
pub const COMP_HEAD: f32 = 62.0;
pub const PARENT_LIST: f32 = 220.0;
pub const MENU_WIDEST: f32 = 320.0;
/// A part of the window.
pub const MENU_TALLEST: f32 = 0.7;
/// A row with a caption under its words.
pub const MENU_TWO_LINES: f32 = 40.0;
/// The box he writes code in when there is no row for it.
pub const CODE_BOX: f32 = 320.0;
/// The line he pulls from one thing to another.
pub const WHIP: f32 = 2.0;
pub const LABEL_SWATCH: f32 = 10.0;
/// The colours of a folder in a menu.
pub const STRIP: [f32; 2] = [40.0, 10.0];
/// The colour picker, and the same with its numbers.
pub const PICKER: [f32; 2] = [272.0, 304.0];
/// Until it has been open once.
pub const PICKER_HEIGHT: f32 = 414.0;
pub const PICKER_FIELD: f32 = 160.0;
pub const PICKER_COMPARE: f32 = 20.0;
pub const TRACK_HEIGHT: f32 = 12.0;
/// A round handle on a colour: how large, and its white ring.
pub const HANDLE: [f32; 2] = [14.0, 2.0];
/// The round glass he picks a colour from the picture with, and its ring.
pub const LOUPE: f32 = 110.0;
pub const LOUPE_RING: f32 = 6.0;
/// In a grid. They get larger, never smaller, until a row is full.
pub const SWATCH_LEAST: f32 = 18.0;
pub const SWATCH_GAP: f32 = 5.0;
pub const SWATCH_DOT: f32 = 5.0;
/// A label colour to choose.
pub const LABEL_TILE: f32 = 18.0;
/// The edge around what is picked, in a grid of pictures or colours.
pub const MARKED: f32 = 2.0;
/// So long the pointer may cross other rows on its way into a submenu, in seconds.
pub const SUBMENU_WAITS: f64 = 0.22;
/// So long he rests with something on its way over a tab before what is behind it comes forward.
pub const CARRY_REST: f32 = 0.3;
/// The field a name is changed in.
pub const RENAME_LEAST: f32 = 72.0;
pub const RENAME_HEIGHT: f32 = 20.0;
/// A search field in the head of a panel, and the least room for the words.
pub const SEARCH_FIELD: f32 = 360.0;
pub const SEARCH_FIELD_LEAST: f32 = 140.0;
pub const SEARCH_WIDTH: f32 = 540.0;
pub const SEARCH_ROW: f32 = 44.0;
pub const SEARCH_LIST: f32 = 380.0;
/// The rows of the list of what can be added.
pub const ADD_LIST: f32 = 240.0;

/// The box beside the pointer, its icon, and where it is from the tip.
pub const TOOL_BOX_SIZE: f32 = 28.0;
pub const TOOL_ICON: f32 = 19.0;
pub const TOOL_BOX_AT: [f32; 2] = [16.0, 18.0];

// ---------- the media ----------
/// A row in the list, a bin, a detail.
pub const MEDIA_ROW: f32 = 24.0;
pub const MEDIA_INDENT: f32 = 12.0;
/// The side column and the details, and how far they can be pulled.
pub const MEDIA_BINS: [f32; 2] = [140.0, 420.0];
pub const MEDIA_DETAILS: [f32; 2] = [200.0, 520.0];
/// What a closed column leaves to pull it out by.
pub const MEDIA_HANDLE: f32 = 8.0;
pub const MEDIA_KEYS: f32 = 84.0;
/// The picture in a row of the list.
pub const MEDIA_MINI: [f32; 2] = [32.0, 18.0];
/// Free under the last row of the list, to click on nothing.
pub const MEDIA_FREE: f32 = 48.0;
pub const BADGE: f32 = 16.0;
pub const MISSING_PICTURE: f32 = 0.3;
/// Rows have a little of the colour of what they are.
pub const ROW_TINT: f32 = 0.05;
/// A large quiet icon where there is nothing to show.
pub const EMPTY: f32 = 0.5;

// ---------- the comps he is inside, over the picture ----------
pub const PATH_ROW: f32 = 34.0;
pub const PATH_INSET: f32 = 6.0;
pub const PILL: f32 = 22.0;
pub const PATH_TEXT: f32 = 11.0;
pub const PATH_LINE: f32 = 16.0;
pub const PATH_LINE_HOT: f32 = 3.0;

/// The window of the app is never smaller, so what stands beside each other never lies on top of each other.
pub const WINDOW_LEAST: [f32; 2] = [640.0, 420.0];
/// How wide minimize, maximize and close are. They are as high as the bar.
pub const WINDOW_BUTTON: f32 = 44.0;
/// Room on the top bar where nothing ever stands, so that he can always move the window.
pub const WINDOW_GRIP: f32 = 40.0;
/// How near the edge of the window he takes hold of its size.
pub const WINDOW_EDGE: f32 = 5.0;

// ---------- the timeline ----------
pub const NAMES_WIDTH: f32 = 280.0;
pub const TRACK: f32 = 48.0;
pub const SUB_ROW: f32 = 22.0;
/// The name of an open track, and how much of a track a layer in it is high.
pub const HEAD_ROW: f32 = 28.0;
pub const LAYER_ROW: f32 = 40.0 / 48.0;
/// The striped edge of what lies under a clip, and how much of a low clip it may be.
pub const UNDER: f32 = 11.0;
pub const UNDER_MOST: f32 = 0.3;
/// The place for how many lie under a clip.
pub const PILE_WIDTH: f32 = 30.0;
/// The bar that stands for the clips of an open track beside its name.
pub const HEAD_BAR: f32 = 5.0;
pub const CLIP_INSET: f32 = 3.0;
/// The easing panel: the least and the most of the height of its curve, and how much of the panel it takes.
pub const EASE_GRAPH: [f32; 2] = [150.0, 460.0];
pub const EASE_GRAPH_PART: f32 = 0.42;
/// Beside the curve, over it and under it.
pub const EASE_MARGIN: [f32; 3] = [64.0, 18.0, 30.0];
pub const EASE_LINE: f32 = 3.0;
pub const EASE_KEY: f32 = 13.0;
pub const EASE_HANDLE: f32 = 6.0;
/// How near a handle a press takes hold of just that one.
pub const EASE_REACH: f32 = 18.0;
/// The same movement as a row of dots.
pub const EASE_STRIP: f32 = 36.0;
pub const EASE_DOT: f32 = 6.0;
pub const EASE_DOT_FILL: f32 = 0.16;
/// The least width of a kept easing, and the height of its small curve.
pub const EASE_TILE: f32 = 76.0;
pub const EASE_TILE_CURVE: f32 = 52.0;
/// So wide that all its fields have room on one line.
pub const EASE_WIDE: f32 = 420.0;
/// How far from the end of a clip he takes hold of it: on the clip, and beside it.
pub const TRIM_HIT: f32 = 14.0;
pub const TRIM_BESIDE: f32 = 8.0;
/// The round handle that makes a fade longer and the small one that bends its line, how far they are from the edges, and
/// how near the pointer takes them. In a lower or narrower clip there are none.
pub const FADE_HANDLE: f32 = 9.0;
pub const FADE_BEND: f32 = 6.0;
pub const FADE_INSET: f32 = 8.0;
pub const FADE_HIT: f32 = 7.0;
pub const FADE_LEAST: [f32; 2] = [40.0, 26.0];
/// A shorter one has no handle on its line.
pub const FADE_BENDS: f32 = 30.0;
/// How dark it is over the line of a fade, and where two clips go over into each other.
pub const FADE_SHADE: f32 = 0.68;
pub const CROSS_SHADE: f32 = 0.45;
pub const TIME_MARGIN: f32 = 24.0;
pub const KEY_SIZE: f32 = 9.0;
pub const KEY_SIZE_SUM: f32 = 8.0;
/// On the rows of values.
pub const KEY_SIZE_ROW: f32 = 7.0;
/// Of the keys that are only shown on a clip.
pub const KEY_SUM_FILL: f32 = 0.22;
/// A key that is not picked, and one outside its clip.
pub const KEY_QUIET: f32 = 0.45;
pub const KEY_OUT_QUIET: f32 = 0.60;
/// Outside its clip: it does nothing there.
pub const KEY_OUT: Color32 = RECORD;
pub const TICK: f32 = 64.0;
/// How far the column of names can be dragged: the least, and the most as a part of the panel.
pub const NAMES_LEAST: f32 = 120.0;
pub const NAMES_MOST: f32 = 0.6;
/// What is left for the clips in a narrow panel.
pub const CLIPS_LEAST: f32 = 40.0;
/// The label colour of a clip: its fill, its edge, and its fill when it is picked.
pub const LABEL_FILL: f32 = 0.28;
pub const LABEL_EDGE: f32 = 0.75;
pub const LABEL_PICKED: f32 = 0.72;
/// The colour of a track, and fainter on the rows of values under it.
pub const TRACK_COLOR: f32 = 0.12;
pub const TRACK_COLOR_ROW: f32 = 0.06;
/// The end of a clip under the pointer.
pub const TRIM_BAR: f32 = 3.0;
pub const TRIM_GLOW: f32 = 18.0;
/// The part of a clip that goes away or is added, and the line where the clip ended before.
pub const LOST: f32 = 0.72;
pub const LOST_EDGE: f32 = 0.25;
pub const WAS: f32 = 2.0;
/// How near something must be to snap with Ctrl.
pub const SNAP: f32 = 12.0;
/// The line through all tracks where a dragged clip starts.
pub const LAND_LINE: f32 = 0.35;
/// A press must go this far in the timeline before it is a drag.
pub const GRAB: f32 = 4.0;
/// Start and End on the ruler: how wide they are to hit, and their flag.
pub const RANGE_HIT: f32 = 10.0;
pub const RANGE_FLAG: f32 = 6.0;
pub const RANGE_FIELD: f32 = 92.0;
pub const WAVE_OFF: f32 = 0.14;
pub const WAVE_INSIDE: f32 = 0.4;
pub const WAVE_STEP: f32 = 3.0;
/// The wave as it is in the file, behind the one that is heard.
pub const WAVE_BEHIND: f32 = 0.28;
/// The row with the volume: when he opens it, and at most.
pub const SOUND_ROW: f32 = 96.0;
pub const SOUND_ROW_MOST: f32 = 240.0;
/// All other rows with a value, when he makes them higher.
pub const VALUES_ROW_MOST: f32 = 120.0;
/// A row lower than this has no line for the volume, and one lower than the next no numbers beside it.
pub const LEVEL_LEAST: f32 = 40.0;
pub const LEVEL_NUMBERS: f32 = 64.0;
/// Over and under the line where it is highest and lowest.
pub const LEVEL_ROOM: [f32; 2] = [7.0, 8.0];
/// The line itself, while he is on it, and the dark edge under it.
pub const LEVEL_LINE: f32 = 1.5;
pub const LEVEL_LINE_LIT: f32 = 2.5;
pub const LEVEL_EDGE: f32 = 4.0;
/// How near the pointer takes the line, and a point on it. Backspace is about a point that is a bit farther away too.
pub const LEVEL_HIT: f32 = 9.0;
pub const POINT_HIT: f32 = 11.0;
pub const POINT_NEAR: f32 = 18.0;
/// The row with the time of a clip: when he opens it, and the lowest and highest it can be.
pub const TIME_ROW: f32 = 180.0;
pub const TIME_ROW_LEAST: f32 = 64.0;
pub const TIME_ROW_MOST: f32 = 480.0;
/// Over the end of the film and under its beginning.
pub const TIME_ROOM: [f32; 2] = [28.0, 20.0];
/// A point, one under the pointer, and the handles beside it that say how soft it is, never closer than this.
pub const TIME_POINT: f32 = 5.0;
pub const TIME_POINT_LIT: f32 = 6.5;
pub const TIME_SOFT_DOT: f32 = 3.5;
pub const TIME_SOFT: f32 = 18.0;
/// The number with a speed is at least this wide, and this is one figure in it.
pub const TIME_PILL: f32 = 58.0;
pub const TIME_FIGURE: f32 = 7.0;
/// How far he pulls it from standing still to a quarter of the speed.
pub const TIME_PULL: f32 = 60.0;
/// From the last point to what makes the film go on, how large that is, and how near the pointer takes it.
pub const TIME_PLUS: f32 = 22.0;
pub const TIME_PLUS_SIZE: f32 = 10.0;
pub const TIME_PLUS_HIT: f32 = 12.0;
/// From a point to its number, above or under it and beside it.
pub const TIME_WORDS: f32 = 15.0;
pub const TIME_BESIDE: f32 = 11.0;
pub const TIME_FIELD: f32 = 116.0;
/// How dark it is where the clip has ended, and the edge of a clip that has no room for the rest.
pub const TIME_HIDDEN: f32 = 0.65;
pub const TIME_BLOCKED: f32 = 3.0;
pub const TIME_TAG: f32 = 16.0;
/// From the tip of the pointer to the middle of what it says.
pub const BESIDE_POINTER: [f32; 2] = [40.0, -22.0];
/// Between two places on the curve of a value with code, and how strong its second number is.
pub const CURVE_STEP: f32 = 3.0;
pub const CURVE_SECOND: f32 = 0.45;
pub const MARKER: f32 = 9.0;
pub const MARKER_HEIGHT: f32 = 14.0;
pub const MARKER_BAR: f32 = 4.0;
pub const MARKER_BAR_FILL: f32 = 0.55;
pub const MARKER_HANDLE: f32 = 6.0;
pub const MARKER_NAME: f32 = 160.0;
pub const MARKER_LINE: f32 = 0.5;
pub const MARKER_BAND: f32 = 0.05;
/// The panel beside the clips, with its pages.
pub const SIDE_WIDTH: f32 = 264.0;
pub const SIDE_LEAST: f32 = 160.0;
pub const SIDE_MOST: f32 = 0.5;
/// Icons under each other that choose a page: how wide the strip is.
pub const ICON_TABS: f32 = CONTROL_SMALL + 2.0 * SPACE_1;
/// The map of the timeline: how high a layer is at least and at most, how high the name of an open track and a row of
/// values are beside it, how much of its colour a layer has, and how much light lies over the part he sees.
pub const MAP_ROW: [f32; 2] = [6.0, 14.0];
pub const MAP_HEAD: f32 = 0.5;
pub const MAP_VALUES: f32 = 0.25;
pub const MAP_FILL: f32 = 0.55;
pub const MAP_SEEN: f32 = 0.07;
/// A layer that others stand alone from.
pub const MAP_HIDDEN: f32 = 0.25;
/// A drawing on a paint clip: its width beside that of a keyframe, where it begins, and how much of the text colour.
pub const DRAWING_WIDTH: f32 = 0.7;
pub const DRAWING_TOP: f32 = 0.45;
pub const DRAWING_QUIET: f32 = 0.55;
/// The line an effect draws across the time its clip is there: how high, and how much of its colour.
pub const PART_LINE: f32 = 4.0;
/// Where he has painted on a cutout, and how much of the colour the line has where it is made.
pub const HINT_MARK: f32 = 8.0;
pub const MADE_LINE: f32 = 0.45;
pub const LINE_FILL: f32 = 0.38;
pub const SEARCH_BUTTON_MAX: f32 = 180.0;

// ---------- nodes ----------
/// A socket for a picture, one for a value, and those of a reroute.
pub const SOCKET: f32 = 9.0;
pub const SOCKET_VALUE: f32 = 7.0;
pub const SOCKET_SMALL: f32 = 6.0;
/// The empty socket that makes a new one.
pub const SOCKET_NEW: f32 = 0.7;
/// On the screen: this near a socket is on it.
pub const SOCKET_NEAR: f32 = 15.0;
/// So far on the screen he must go before a press on a socket pulls a wire.
pub const PULL_STARTS: f64 = 4.0;
/// A wire for pictures, for values, and one that is meant now.
pub const WIRE: f32 = 1.5;
pub const WIRE_VALUE: f32 = 1.0;
pub const WIRE_HOT: f32 = 3.0;
pub const WIRE_DASH: [f32; 2] = [3.0, 2.0];
pub const PULL_DASH: [f32; 2] = [4.0, 4.0];
/// How much is left of a wire he has pulled out.
pub const PULLED_OUT: f32 = 0.2;
/// The colour of a node, on its header.
pub const NODE_TINT: f32 = 0.28;
pub const FRAME_FILL: f32 = 0.9;
/// The edge of a node that he can pull.
pub const NODE_GRIP: f32 = 6.0;
/// Around what is done again, more for every repeat inside it.
pub const REPEAT_ROOM: f32 = 14.0;
/// The box he picks with.
pub const PICK_FILL: f32 = 0.12;
/// How far a graph can be zoomed, how far it is when all of it is shown, and the room around it then.
pub const NODES_ZOOM: [f32; 2] = [0.05, 3.0];
/// Below this nothing on a node can be read, so only its shape and colour are drawn.
pub const NODES_FAR: f32 = 0.3;
/// The dots of a board are never closer than this.
pub const DOTS_APART: f32 = 12.0;
pub const NODES_FIT: [f32; 2] = [0.05, 1.5];
pub const NODES_MARGIN: f32 = 40.0;
/// The list of inputs beside the nodes.
pub const NODES_SIDE: f32 = 200.0;
pub const NODES_PICKER: f32 = 220.0;
/// How many use something.
pub const COUNT: f32 = 18.0;
pub const COUNT_FILL: f32 = 0.28;

// ---------- corners ----------
pub const RADIUS: CornerRadius = CornerRadius::same(3);
pub const RADIUS_SMALL: CornerRadius = CornerRadius::same(2);
/// The round ends of a line as high as [`TRACK_HEIGHT`].
pub const RADIUS_TRACK: CornerRadius = CornerRadius::same(6);
/// Round ends on something as high as [`PILL`].
pub const RADIUS_PILL: CornerRadius = CornerRadius::same(11);
/// What floats: the colour picker, the box beside the pointer, numbers while he drags.
pub const RADIUS_FLOATING: CornerRadius = CornerRadius::same(6);
pub const SQUARE: CornerRadius = CornerRadius::ZERO;
/// Fields that stand in a row share their inner edges.
pub const LEFT_END: CornerRadius = CornerRadius { nw: 3, ne: 0, sw: 3, se: 0 };
pub const RIGHT_END: CornerRadius = CornerRadius { nw: 0, ne: 3, sw: 0, se: 3 };

/// A tab that stands on what it belongs to.
pub const TOP_END: CornerRadius = CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 };

/// What is so near an edge of the window has its tooltip beside it.
pub const TIP_EDGE: f32 = 80.0;
pub const TOOLTIP_DELAY: f32 = 0.35;
/// The pointer must go this far before a press is a drag.
pub const DRAG_STARTS: f32 = 2.0;
/// The same for something that is dragged to a new order.
pub const SORT_STARTS: f32 = 4.0;
/// How long the others take to slide aside, in seconds.
pub const SORT_SLIDES: f32 = 0.16;
/// This near the edge of its list, something that is dragged makes it scroll.
pub const SORT_SCROLLS: f32 = 28.0;
pub const DASH: [f32; 2] = [4.0, 3.0];
/// Two clicks within this time are a double-click, in seconds.
pub const DOUBLE_CLICK: f64 = 0.4;

/// How text looks, by what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    /// Names on clips.
    Small,
    /// Labels, tooltips, rows.
    Label,
    /// What is chosen in a dropdown.
    LabelStrong,
    /// The name of the comp over the viewer.
    LabelBold,
    Menu,
    MenuStrong,
    /// What he types in search.
    Large,
    /// EVERY number: fields, time, sizes.
    Number,
    NumberSmall,
    NumberThin,
    Ruler,
    /// What he writes in the code of a value.
    Code,
}

/// The letters are drawn for the size they are read at.
const READING_SIZE: f32 = 12.0;

/// How far the letters reach over and under their line, as parts of their size, when a line is put in the
/// middle of its row. One pair for all fonts, so that names and numbers in a row stand on the same line.
pub(crate) const ASCENT: f32 = 0.966;
pub(crate) const DESCENT: f32 = 0.286;

const SANS: &str = "sans";
const SANS_STRONG: &str = "sans_strong";
const SANS_BOLD: &str = "sans_bold";
const NUMBERS: &str = "numbers";
const NUMBERS_THIN: &str = "numbers_thin";
const CODE: &str = "code";

impl Type {
    pub fn font(self) -> FontId {
        let (size, family) = match self {
            Self::Small => (11.0, SANS),
            Self::Label => (12.0, SANS),
            Self::LabelStrong => (12.0, SANS_STRONG),
            Self::LabelBold => (12.0, SANS_BOLD),
            Self::Menu => (13.0, SANS),
            Self::MenuStrong => (13.0, SANS_STRONG),
            Self::Large => (15.0, SANS),
            Self::Number => (12.0, NUMBERS),
            Self::NumberSmall => (11.0, NUMBERS),
            Self::NumberThin => (12.0, NUMBERS_THIN),
            Self::Ruler => (10.0, NUMBERS_THIN),
            Self::Code => (12.0, CODE),
        };
        FontId::new(size, FontFamily::Name(family.into()))
    }
}

/// The colour of what lies in the media: films orange, pictures yellow, sound green, comps violet.
pub fn kind(code: &str) -> Color32 {
    let label_of = match code {
        "video" => "orange",
        "image" => "yellow",
        "audio" => "green",
        "comp" => "violet",
        _ => "cyan",
    };
    label(label_of).unwrap_or(TEXT_MUTED)
}

/// A saved label colour: a code name from [`LABELS`], or `#rrggbb`.
pub fn label(code: &str) -> Option<Color32> {
    let own = code.strip_prefix('#').and_then(|hex| u32::from_str_radix(hex, 16).ok()).map(grey);
    own.or_else(|| LABELS.iter().find(|(name, _)| *name == code).map(|(_, color)| *color))
}

/// `amount` of `top` in `under`, both solid: CSS `color-mix(in srgb, ..)`.
pub fn mix(top: Color32, amount: f32, under: Color32) -> Color32 {
    under.lerp_to_gamma(top, amount)
}

/// The colour, this much of it there.
pub fn faded(color: Color32, amount: f32) -> Color32 {
    color.gamma_multiply(amount)
}

pub(crate) fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    ctx.all_styles_mut(style);
    ctx.options_mut(|o| {
        o.input_options.max_click_dist = DRAG_STARTS;
        // However long he holds it still, it is a click.
        o.input_options.max_click_duration = f64::INFINITY;
        o.input_options.max_double_click_delay = DOUBLE_CLICK;
        o.zoom_with_keyboard = false;
    });
}

fn fonts() -> FontDefinitions {
    let sans: &'static [u8] = include_bytes!("../../app_text/assets/magnus-sans.ttf");
    // The same letters with digits that are equally wide, so that a number does not move while it changes.
    let numbers: &'static [u8] = include_bytes!("../assets/magnus-sans-numbers.ttf");
    let code: &'static [u8] = include_bytes!("../assets/google-sans-code.ttf");
    let mut fonts = FontDefinitions::empty();
    let weights = [
        (SANS, sans, 400.0),
        (SANS_STRONG, sans, 500.0),
        (SANS_BOLD, sans, 700.0),
        (NUMBERS, numbers, 500.0),
        (NUMBERS_THIN, numbers, 400.0),
        (CODE, code, 500.0),
    ];
    for (name, bytes, weight) in weights {
        let mut data = FontData::from_static(bytes);
        data.tweak.coords = egui::epaint::text::VariationCoords::new([("wght", weight), ("opsz", READING_SIZE)]);
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        // A letter one of them does not have is taken from the other.
        let other = if name == CODE { SANS } else { CODE };
        fonts.families.insert(FontFamily::Name(name.into()), vec![name.to_owned(), other.to_owned()]);
    }
    fonts.families.insert(FontFamily::Proportional, vec![SANS.to_owned()]);
    fonts.families.insert(FontFamily::Monospace, vec![CODE.to_owned()]);
    fonts
}

fn style(style: &mut Style) {
    style.interaction.tooltip_delay = TOOLTIP_DELAY;
    style.interaction.selectable_labels = false;
    style.interaction.show_tooltips_only_when_still = false;
    style.spacing.item_spacing = egui::Vec2::ZERO;
    style.spacing.menu_margin = Margin::same(4);
    style.animation_time = 0.12;
    let look = &mut style.visuals;
    *look = egui::Visuals::dark();
    // As thin as the letters are drawn. What egui does for dark windows makes every word half a weight bolder.
    look.text_options.color_transfer_function = egui::epaint::FontColorTransferFunction::Off;
    look.override_text_color = Some(TEXT);
    look.window_shadow = egui::Shadow::NONE;
    look.popup_shadow = egui::Shadow::NONE;
    look.window_fill = floating();
    look.panel_fill = bg();
    look.extreme_bg_color = surface();
    look.text_edit_bg_color = Some(Color32::TRANSPARENT);
    look.window_stroke = Stroke::new(HAIRLINE, surface_overlay());
    look.menu_corner_radius = RADIUS_FLOATING;
    look.selection.bg_fill = mix(accent(), 0.35, surface());
    look.selection.stroke = Stroke::new(HAIRLINE, TEXT);
    look.text_cursor.stroke = Stroke::new(HAIRLINE, TEXT);
    look.window_corner_radius = RADIUS;
}

/// A colour from the project, as the screen shows it. One that is brighter than white keeps its hue.
pub fn picked(color: [f64; 4]) -> Color32 {
    let picked = Picked::of(color, None);
    let [r, g, b, _] = screen(picked.screen()).to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (picked.alpha.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// A colour the screen can show: red, green and blue from 0 to 1.
pub fn screen([r, g, b]: [f64; 3]) -> Color32 {
    let [r, g, b] = [r, g, b].map(|n| (n.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}

/// A picture is shown with its own colours.
pub const AS_IT_IS: Color32 = Color32::WHITE;
/// Where a mask hides what it is on.
pub const MASKED_OUT: Color32 = Color32::BLACK;
/// The dark end of what is mixed with light.
pub const NO_LIGHT: Color32 = Color32::BLACK;

// ---------- light and colour ----------
/// How high the histogram is, and how much of that its tallest part takes.
pub const HISTOGRAM: f32 = 112.0;
pub const HISTOGRAM_TOP: f32 = 0.94;
/// Red, green and blue in it. They are added where they meet, so together they are grey.
pub const HISTOGRAM_COLORS: [Color32; 3] = [
    Color32::from_rgba_premultiplied(0x74, 0x2F, 0x2C, 0),
    Color32::from_rgba_premultiplied(0x2C, 0x68, 0x3A, 0),
    Color32::from_rgba_premultiplied(0x2F, 0x4B, 0x8C, 0),
];
/// Red, green and blue of what the pointer is on.
pub const COLOR_LINES: [Color32; 3] = [grey(0xE5_60_5C), grey(0x5F_BF_72), grey(0x5E_8F_E6)];
/// Something has become all black, or all white.
pub const LOST_BLACK: Color32 = grey(0x5E_8F_E6);
pub const LOST_WHITE: Color32 = grey(0xE5_60_5C);
/// A wheel: the widest it gets, the ring around it that is only the hue, and the strong edge of that.
pub const WHEEL: f32 = 150.0;
pub const WHEEL_RING: f32 = 9.0;
pub const WHEEL_EDGE: f32 = 6.0;
/// How near its mark he takes hold of it.
pub const WHEEL_REACH: f32 = 14.0;
/// The dot before a colour of the mixer.
pub const COLOR_DOT: f32 = 8.0;
/// Under the sliders of the white balance.
pub const COLD_TO_WARM: [Color32; 3] = [grey(0x4C_7F_D8), grey(0x8A_8A_90), grey(0xE0_A5_3A)];
pub const GREEN_TO_PINK: [Color32; 3] = [grey(0x58_B0_5C), grey(0x8A_8A_90), grey(0xC9_5F_BE)];

/// A colour by its hue in degrees, how strong it is and how light, from 0 to 1.
pub fn tone(hue: f64, strength: f64, light: f64) -> Color32 {
    let wide = strength * (1.0 - (2.0 * light - 1.0).abs());
    let [r, g, b] = app_color::hue_color(hue).map(|n| ((light + (n - 0.5) * wide) * 255.0).round() as u8);
    Color32::from_rgb(r, g, b)
}
