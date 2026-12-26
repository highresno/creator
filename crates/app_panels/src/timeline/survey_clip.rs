//! What a clip of a camera track shows: how far the points were off in each frame, and how far the work is.

use super::sight::{Clip, Sight};
use app_commands::{Doubt, POOR, SurveyFrame, SurveyState};
use app_project::{Layer, schema::Unit};
use app_ui_kit::numbers::unit;
use app_ui_kit::paint::{progress, text_in};
use app_ui_kit::tokens::{self, Type};
use app_ui_kit::{Align2, Color32, Desk, Painter, Rect, pos2};

/// So far off a frame reaches to the top of the clip, in pixels of the film.
const TOP: f32 = 2.0 * POOR;
/// A frame that is hardly off at all is seen too.
const LEAST: f32 = 0.06;

pub fn draw(painter: &Painter, desk: &Desk, sight: &Sight, clip: &Clip, shade: impl Fn(Color32) -> Color32) {
    let (rect, survey) = (clip.rect.shrink(tokens::HAIRLINE), clip.layer.id);
    if let Some(part) = desk.app.surveys.part(survey) {
        let line = Rect::from_min_max(pos2(rect.left(), rect.bottom() - tokens::PART_LINE), rect.max);
        return progress(painter, line, part as f32);
    }
    for SurveyFrame { ends: [from, to], error } in desk.app.survey_frames(survey) {
        let high = rect.height() * (error / TOP).clamp(LEAST, 1.0);
        let (left, right) = (sight.x(from), sight.x(to));
        let color = if error > POOR { tokens::DANGER } else { tokens::TEXT };
        let bar = Rect::from_min_max(
            pos2(left, rect.bottom() - high),
            pos2(right.max(left + tokens::HAIRLINE), rect.bottom()),
        );
        painter.rect_filled(bar.intersect(rect), tokens::SQUARE, shade(tokens::faded(color, tokens::TINT_EDGE)));
    }
}

fn words(state: SurveyState) -> String {
    match state {
        SurveyState::Working(part) => format!("{:.0} %", part * 100.0),
        SurveyState::Solved { error, doubt } => {
            let pixels = format!("{error:.2} {}", unit(Unit::Pixels));
            let why = match doubt {
                Some(Doubt::OnlyTurns) => "survey.only_turns",
                Some(Doubt::Narrow) => "survey.narrow",
                None => return pixels,
            };
            format!("{} \u{b7} {pixels}", app_labels::text(why))
        }
    }
}

/// How good the whole of it is, at the end of the clip. Gives where it begins.
pub fn sum(painter: &Painter, desk: &Desk, layer: &Layer, rect: Rect) -> Option<f32> {
    let words = words(desk.app.survey_state(layer.id)?);
    let room = rect.shrink2(app_ui_kit::vec2(tokens::SPACE_2, 0.0));
    Some(text_in(painter, room, Align2::RIGHT_CENTER, &words, Type::Small, tokens::TEXT).left())
}
