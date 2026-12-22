//! The colours the windows draw with.
//!
//! `crate::theme` holds every number — sizes, spacing, how far one tone leans
//! toward another — and names no toolkit (ADR 0093). What is here is the half
//! that cannot be a number: a colour is the toolkit's type, taken from
//! gpui-component's theme so that it follows the system light/dark setting.
//! **Never a fixed RGB value** — it would look right in one theme and wrong
//! in the other.

use gpui::{FontWeight, Hsla};
use gpui_component::Theme;

use crate::theme;

/// Weight of the lines the user caused and of the session banner. The
/// theme has no tone louder than its ordinary text, so the landmarks
/// people scroll to are told apart by weight instead.
pub const LOG_LANDMARK_WEIGHT: FontWeight = FontWeight::SEMIBOLD;

/// Fill for a header or footer band: the text colour, mostly transparent,
/// over the window background.
pub fn chrome_fill(theme: &Theme) -> Hsla {
    theme.foreground.opacity(theme::CHROME_FILL_LERP)
}

/// The header band while editing: leans toward the warning colour,
/// enough to say "this is not the ordinary window", not enough to shout
/// (v0.4 screen design §2.4).
pub fn edit_mode_fill(theme: &Theme) -> Hsla {
    theme.warning.opacity(theme::EDIT_MODE_LERP)
}

/// The footer band for validation errors and confirmations. Leans
/// further — it is asking for a decision (screen design §6.4/§7).
pub fn warn_band_fill(theme: &Theme) -> Hsla {
    theme.warning.opacity(theme::WARN_BAND_LERP)
}

/// Zebra striping for a table's body rows: barely there, enough for the
/// eye to stay on a row across a wide table.
pub fn table_stripe(theme: &Theme) -> Hsla {
    theme.foreground.opacity(theme::TABLE_STRIPE_LERP)
}

/// Full-row fill behind the selected navigation entry: a quiet grey,
/// like Explorer's selection, not an accent colour (owner decision
/// 2026-07-22).
pub fn sidebar_selection_fill(theme: &Theme) -> Hsla {
    theme.foreground.opacity(theme::NAV_SELECTION_LERP)
}

/// Full-row fill under the pointer, one step quieter than the selection.
pub fn sidebar_hover_fill(theme: &Theme) -> Hsla {
    theme.foreground.opacity(theme::NAV_HOVER_LERP)
}

/// Fill for a box that has to stand out from the tables around it.
pub fn highlight_fill(theme: &Theme) -> Hsla {
    theme.foreground.opacity(theme::HIGHLIGHT_FILL_LERP)
}

/// The log's time column, and the mechanics under a decision.
pub fn log_weak_text(theme: &Theme) -> Hsla {
    theme.muted_foreground
}

/// A decision line, and the landmarks (which differ by weight).
pub fn log_text(theme: &Theme) -> Hsla {
    theme.foreground
}
