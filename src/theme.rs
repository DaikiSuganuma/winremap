//! One place for every size, spacing and colour the application draws with.
//!
//! Not a user-facing setting — this is a developer file (owner decision
//! 2026-07-21). The point is that "how big does the settings window open"
//! and "what colour is a table header" are answerable, and changeable, by
//! reading one file instead of hunting through the widget code.
//!
//! It covers both rendering stacks WinRemap uses: the egui windows
//! (settings, log) and the GDI overlay panels (the macro-recording banner,
//! the IME indicator). They cannot share types — egui has `Color32`, Win32
//! has `COLORREF` — but they can share a file, which is what makes "what
//! colour is that panel" a question with one place to look.
//!
//! **egui sizes are constants; egui colours are functions.** Every colour here is
//! derived from egui's current `Visuals` rather than written as an RGB
//! value, because both windows follow the system light/dark theme. A
//! hardcoded colour would look right in one theme and wrong in the other.
//! What this module fixes is the *relationship* — the header band takes the
//! text colour and the header text takes the background, and that is what
//! "reversed" means here.

use eframe::egui;
use windows::Win32::Foundation::COLORREF;

// ---- Window sizes --------------------------------------------------------

/// The settings window, in points. Tall enough that a keymap's apps, rules
/// and the notes under them fit without scrolling on a 1080p screen (owner
/// decision 2026-07-21). Not remembered between openings, so this is what
/// people see every time.
pub const CONFIG_WINDOW: [f32; 2] = [1120.0, 860.0];

/// The log window, in points. Wide enough for a debug line without wrapping,
/// now that each one carries a time and a tag ahead of it, and tall enough
/// to hold a few seconds of the detailed view, which prints three lines for
/// every one the simple view shows (owner request 2026-07-28).
pub const LOG_WINDOW: [f32; 2] = [900.0, 720.0];

/// The invisible host viewport that owns the event loop (ADR 0037). One
/// pixel, parked off-screen: eframe shows its root window after the first
/// frame no matter what, so it is built to be harmless when shown.
pub const HOST_WINDOW: [f32; 2] = [1.0, 1.0];
pub const HOST_POSITION: [f32; 2] = [-32000.0, -32000.0];

// ---- Type scale ----------------------------------------------------------

/// Section titles, bigger than body text and sitting under a rule, so a long
/// detail pane reads as parts rather than one wall.
pub const SECTION_TEXT: f32 = 17.0;
/// The recorded macro, which is the one value in the settings window that
/// changes while you watch it.
pub const HIGHLIGHT_TEXT: f32 = 16.0;

// ---- Spacing -------------------------------------------------------------

/// Room around the text inside every button and checkbox (owner decision
/// 2026-07-21). Buttons are wider than they are tall: a label reads as
/// cramped long before it looks short.
pub const BUTTON_PADDING: f32 = 8.0;
pub const BUTTON_SIDE_PADDING: f32 = 8.0;

/// Room around cell text. Applied as grid spacing, so half of it lands on
/// each side of the gap between two cells.
pub const CELL_PAD: i8 = 4;

/// Room between a table's own border and the cells at its edges. Wider than
/// the gap between cells, because text touching a rule is hard to read; kept
/// equal on both sides so the header band stays centred in the frame.
pub const EDGE_PAD: i8 = 8;

/// A note reads as belonging to the table it sits under only if there is a
/// clear break between them.
pub const NOTE_GAP: f32 = 8.0;

/// Whitespace between sections of the detail pane. There is no rule between
/// them (owner decision 2026-07-21: the window had accumulated too many
/// lines to read comfortably), so this gap is the only thing separating one
/// section from the last — which is why it is generous.
pub const SECTION_GAP: f32 = 20.0;

/// Margin inside a window's chrome — the log window's header and footer,
/// the settings window's file header. Equal on all four sides so the
/// controls sit clear of both the window edge and the content they top or
/// tail (owner decision 2026-07-21).
pub const PANEL_PAD: i8 = 8;

/// Height of one row in the settings window's navigation tree. Taller than
/// the text so the full-width selection fill reads as a band, like
/// Explorer's (v0.4 screen design §3).
pub const NAV_ROW_HEIGHT: f32 = 24.0;

/// Indent for tree children under their group heading. There is no
/// expand/collapse, so this is the only thing that draws the hierarchy.
pub const NAV_INDENT: f32 = 18.0;

/// Padding inside a highlighted box, so its fill reads as a surface rather
/// than as ink spilled behind the text.
pub const HIGHLIGHT_PAD: i8 = 10;

/// Corner rounding for highlighted boxes.
pub const HIGHLIGHT_ROUNDING: u8 = 6;

// ---- The log window's rows ----------------------------------------------

/// Width of the log's time column. Wide enough for `HH:MM:SS.mmm` in the
/// monospace face; the stamp is what tells a reader that two lines came from
/// two different moments, which is the one thing the old flat list could not
/// say (owner request 2026-07-28).
pub const LOG_TIME_WIDTH: f32 = 96.0;

/// Width of the log's tag column, sized to the longest tag in either
/// language (`[injected]`).
pub const LOG_TAG_WIDTH: f32 = 92.0;

/// Gap between the log's columns. Bigger than the default item spacing: the
/// columns are the only thing dividing the row, since drawing rules for a
/// list this long would be noise.
pub const LOG_COLUMN_GAP: f32 = 10.0;

/// Space between the log header's two checkboxes. Without it they read as
/// one control with two checkmarks, since a checkbox's own label sits right
/// against the next widget (owner request 2026-07-29).
pub const LOG_CONTROL_GAP: f32 = 12.0;

/// How far a mechanics line is pushed right of the decision it belongs to.
/// Small on purpose — it groups without turning the log into a tree.
pub const LOG_DETAIL_INDENT: f32 = 14.0;

// ---- Icons ---------------------------------------------------------------

/// Icons are sized to the text they sit beside rather than to a constant, so
/// they match at any font scale (owner decision 2026-07-21: they were
/// drawing at their source resolution and towering over the labels).
pub fn icon_size(ui: &egui::Ui, style: &egui::TextStyle) -> f32 {
    ui.text_style_height(style)
}

/// An icon on a button matches the button label's height.
pub fn button_icon_size(ui: &egui::Ui) -> f32 {
    icon_size(ui, &egui::TextStyle::Button)
}

/// An icon beside body text — a link, a section heading — matches that text.
pub fn body_icon_size(ui: &egui::Ui) -> f32 {
    icon_size(ui, &egui::TextStyle::Body)
}

// ---- Colours -------------------------------------------------------------

/// How far a window's chrome is pushed from the panel background toward the
/// text colour. Just enough to read as a band rather than as part of the
/// content — the windows had too many hairlines already, so the separation
/// is carried by tone instead of by a rule.
const CHROME_FILL_LERP: f32 = 0.05;

/// How far a highlighted box's fill is pushed from the panel background
/// toward the text colour. Enough to read as a distinct surface, not so far
/// that it competes with the tables around it.
const HIGHLIGHT_FILL_LERP: f32 = 0.10;

/// How far the edit-mode header leans toward the warning colour: enough to
/// say "this is not the ordinary window", not enough to shout (v0.4 screen
/// design §2.4).
const EDIT_MODE_LERP: f32 = 0.12;

/// The footer's confirmation/validation bands lean further — they are asking
/// for a decision.
const WARN_BAND_LERP: f32 = 0.18;

/// Fill for a header or footer band.
pub fn chrome_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals
        .panel_fill
        .lerp_to_gamma(visuals.text_color(), CHROME_FILL_LERP)
}

/// The header band while editing (v0.4 screen design §2.4).
pub fn edit_mode_frame(visuals: &egui::Visuals) -> egui::Frame {
    egui::Frame::new()
        .fill(
            visuals
                .panel_fill
                .lerp_to_gamma(visuals.warn_fg_color, EDIT_MODE_LERP),
        )
        .inner_margin(egui::Margin::same(PANEL_PAD))
}

/// The footer band for validation errors and confirmations (screen design
/// §6.4/§7).
pub fn warn_band_frame(visuals: &egui::Visuals) -> egui::Frame {
    egui::Frame::new()
        .fill(
            visuals
                .panel_fill
                .lerp_to_gamma(visuals.warn_fg_color, WARN_BAND_LERP),
        )
        .inner_margin(egui::Margin::same(PANEL_PAD))
}

/// The frame a header or footer panel draws itself with: the band's fill
/// plus the margin its controls sit in.
pub fn chrome_frame(visuals: &egui::Visuals) -> egui::Frame {
    egui::Frame::new()
        .fill(chrome_fill(visuals))
        .inner_margin(egui::Margin::same(PANEL_PAD))
}

/// The stroke enclosing a table.
pub fn table_border(visuals: &egui::Visuals) -> egui::Stroke {
    visuals.widgets.noninteractive.bg_stroke
}

/// The header band's fill: the text colour, so the row reads as reversed.
pub fn table_header_bg(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.text_color()
}

/// The header band's text: the window background, the other half of the
/// reversal. Following the theme rather than being fixed is what keeps it
/// readable in both light and dark.
pub fn table_header_text(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.extreme_bg_color
}

/// Zebra striping for odd body rows.
pub fn table_stripe(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.faint_bg_color
}

/// How far the navigation tree's selected row is pushed toward the text
/// colour: a quiet grey, like Explorer's selection, not egui's accent blue
/// (owner decision 2026-07-22).
const NAV_SELECTION_LERP: f32 = 0.14;
const NAV_HOVER_LERP: f32 = 0.07;

/// Full-row fill behind the selected navigation entry.
pub fn sidebar_selection_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals
        .panel_fill
        .lerp_to_gamma(visuals.text_color(), NAV_SELECTION_LERP)
}

/// Full-row fill under the pointer, one step quieter than the selection.
pub fn sidebar_hover_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals
        .panel_fill
        .lerp_to_gamma(visuals.text_color(), NAV_HOVER_LERP)
}

/// The log's time column, and the mechanics under a decision: on the page
/// but not what the eye lands on first. What makes the detailed view
/// readable is that the decisions stay legible through it.
pub fn log_weak_text(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.weak_text_color()
}

/// A decision line — the answer to "what did WinRemap do with that key".
pub fn log_decision_text(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.text_color()
}

/// A line the user caused, and the session banner. The loudest tone in the
/// window, because these are the landmarks people scroll to.
pub fn log_action_text(visuals: &egui::Visuals) -> egui::Color32 {
    visuals.strong_text_color()
}

/// Fill for a box that has to stand out from the tables around it.
pub fn highlight_fill(visuals: &egui::Visuals) -> egui::Color32 {
    visuals
        .panel_fill
        .lerp_to_gamma(visuals.text_color(), HIGHLIGHT_FILL_LERP)
}

/// The stroke around a highlighted box.
pub fn highlight_stroke(visuals: &egui::Visuals) -> egui::Stroke {
    visuals.widgets.noninteractive.bg_stroke
}

// ---- The gpui windows ----------------------------------------------------

/// What the gpui windows draw with (ADR 0089). Sizes that both stacks share
/// are the constants above; this holds what only gpui needs and the colours,
/// which come from gpui-component's theme the way egui's come from `Visuals`
/// — following the system light/dark setting, never a fixed RGB value.
#[cfg(feature = "gpui-gui")]
pub mod gpui_windows {
    use gpui::{FontWeight, Hsla};
    use gpui_component::Theme;

    /// What a window leaves free of the screen when the screen is too small
    /// for its usual size: room for its own title bar and for the taskbar.
    pub const SCREEN_MARGIN: f32 = 96.0;

    /// Height of one line of the log. Fixed, because the list lays every row
    /// out from the measurement of one: a row that came out taller would push
    /// everything below it out of place.
    pub const LOG_ROW_HEIGHT: f32 = 20.0;

    /// Weight of the lines the user caused and of the session banner. The
    /// theme has no tone louder than its ordinary text, so the landmarks
    /// people scroll to are told apart by weight instead.
    pub const LOG_LANDMARK_WEIGHT: FontWeight = FontWeight::SEMIBOLD;

    /// Fill for a header or footer band: the text colour, mostly transparent,
    /// over the window background — the same tone the egui bands mix.
    pub fn chrome_fill(theme: &Theme) -> Hsla {
        theme.foreground.opacity(super::CHROME_FILL_LERP)
    }

    /// Width of the settings window's navigation tree, and of the notation
    /// legend on the other side of the detail pane.
    pub const NAV_WIDTH: f32 = 220.0;
    pub const LEGEND_WIDTH: f32 = 240.0;

    /// The line under a key-notation box — its reading, or what is wrong
    /// with it — and the small print of the key-name reference.
    pub const FEEDBACK_TEXT: f32 = 12.0;

    /// Width of the comment column in an editable rule table. Fixed, so the
    /// output box beside it takes what a wide window has to spare and the
    /// comment still has room to be read in a narrow one.
    pub const EDIT_COMMENT_WIDTH: f32 = 150.0;

    /// Width of a numeric setting's slider.
    pub const SLIDER_WIDTH: f32 = 220.0;

    /// Width of the key-name reference behind the `?` buttons.
    pub const KEY_HELP_WIDTH: f32 = 360.0;

    /// The header band while editing: leans toward the warning colour,
    /// enough to say "this is not the ordinary window", not enough to shout
    /// (v0.4 screen design §2.4).
    pub fn edit_mode_fill(theme: &Theme) -> Hsla {
        theme.warning.opacity(super::EDIT_MODE_LERP)
    }

    /// The footer band for validation errors and confirmations. Leans
    /// further — it is asking for a decision (screen design §6.4/§7).
    pub fn warn_band_fill(theme: &Theme) -> Hsla {
        theme.warning.opacity(super::WARN_BAND_LERP)
    }

    /// Zebra striping for a table's body rows: barely there, enough for the
    /// eye to stay on a row across a wide table.
    pub fn table_stripe(theme: &Theme) -> Hsla {
        theme.foreground.opacity(0.03)
    }

    /// Full-row fill behind the selected navigation entry: a quiet grey,
    /// like Explorer's selection, not an accent colour (owner decision
    /// 2026-07-22).
    pub fn sidebar_selection_fill(theme: &Theme) -> Hsla {
        theme.foreground.opacity(super::NAV_SELECTION_LERP)
    }

    /// Full-row fill under the pointer, one step quieter than the selection.
    pub fn sidebar_hover_fill(theme: &Theme) -> Hsla {
        theme.foreground.opacity(super::NAV_HOVER_LERP)
    }

    /// Fill for a box that has to stand out from the tables around it.
    pub fn highlight_fill(theme: &Theme) -> Hsla {
        theme.foreground.opacity(super::HIGHLIGHT_FILL_LERP)
    }

    /// The log's time column, and the mechanics under a decision.
    pub fn log_weak_text(theme: &Theme) -> Hsla {
        theme.muted_foreground
    }

    /// A decision line, and the landmarks (which differ by weight).
    pub fn log_text(theme: &Theme) -> Hsla {
        theme.foreground
    }
}

// ---- Overlay panels (Win32/GDI) -----------------------------------------

// The macro-recording banner (`macro_record/banner.rs`) and the IME
// indicator (`ime_indicator/overlay.rs`) are layered GDI windows, not egui.
// They do not follow the system light/dark theme — a translucent panel
// floating over someone else's window has no background to match — so unlike
// the values above these are fixed.

/// Near-black panel body, shared by both overlays so they read as parts of
/// the same application.
pub const OVERLAY_BG: COLORREF = COLORREF(0x0020_1C1C);
/// Primary text on that body.
pub const OVERLAY_TEXT: COLORREF = COLORREF(0x00FF_FFFF);
/// Secondary text — the app name under the IME glyph.
pub const OVERLAY_LABEL: COLORREF = COLORREF(0x00D0_D0D0);

/// Face used by both overlays. GDI font substitution covers its absence.
pub const OVERLAY_FONT_FACE: &str = "Yu Gothic UI";
/// Semibold: reads better than regular at high translucency.
pub const OVERLAY_FONT_WEIGHT: i32 = 600;

/// Banner alpha. Fixed, unlike the IME panel's configurable opacity: this is
/// a status line rather than a decoration.
pub const BANNER_OPACITY: u8 = 230;
/// LOGFONT height; negative means character height rather than cell height.
pub const BANNER_FONT_HEIGHT: i32 = -18;
/// Room left and right of the banner's line.
pub const BANNER_PADDING_X: i32 = 20;
pub const BANNER_HEIGHT: i32 = 44;
/// Gap between the banner and the bottom of the work area, so it clears the
/// taskbar without sitting flush against it.
pub const BANNER_MARGIN_BOTTOM: i32 = 24;
/// Never take more than this share of the work area's width; longer lines
/// get an ellipsis instead.
pub const BANNER_MAX_WIDTH_PERCENT: i32 = 80;
