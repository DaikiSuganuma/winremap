//! One place for every size and spacing the application draws with, and for
//! the relationships between its colours.
//!
//! Not a user-facing setting — this is a developer file (owner decision
//! 2026-07-21). The point is that "how big does the settings window open"
//! and "how far does the edit-mode header lean toward the warning colour" are
//! answerable, and changeable, by reading one file instead of hunting through
//! the widget code.
//!
//! It covers both rendering stacks WinRemap uses: the windows (settings, log)
//! and the GDI overlay panels (the macro-recording banner, the IME
//! indicator).
//!
//! **No GUI toolkit is named here** (ADR 0093). The windows follow the system
//! light/dark theme, so their colours are not RGB values but *relationships*
//! — "the header band is the text colour at this strength over the window
//! background" — and the strength is the number kept here. The drawing layer
//! (`gui/gpui/look.rs`) turns it into the toolkit's colour type. The overlay
//! panels float over other applications and follow no theme, so theirs are
//! fixed values.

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

/// What a window leaves free of the screen when the screen is too small
/// for its usual size: room for its own title bar and for the taskbar.
pub const SCREEN_MARGIN: f32 = 96.0;

// ---- Type scale ----------------------------------------------------------

/// Section titles, bigger than body text and sitting under a rule, so a long
/// detail pane reads as parts rather than one wall.
pub const SECTION_TEXT: f32 = 17.0;
/// The recorded macro, which is the one value in the settings window that
/// changes while you watch it.
pub const HIGHLIGHT_TEXT: f32 = 16.0;

/// The line under a key-notation box — its reading, or what is wrong
/// with it — and the small print of the key-name reference.
pub const FEEDBACK_TEXT: f32 = 12.0;

// ---- Spacing -------------------------------------------------------------

/// Room around cell text.
pub const CELL_PAD: i8 = 4;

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

/// Room above the first row of the tree, and beside its rows and headings.
pub const NAV_TOP_GAP: f32 = 4.0;
pub const NAV_ROW_PAD: f32 = 6.0;

/// Clear space over the tree's group heading, which is what sets the group
/// apart from the entry above it.
pub const NAV_HEADING_GAP: f32 = 8.0;

/// Room above the first line of a detail pane and of the legend, so the two
/// start level with each other.
pub const PANE_TOP_GAP: f32 = 8.0;

/// Between a key-notation box and the line that reads it back: close enough
/// to belong to the box and to nothing else.
pub const FEEDBACK_GAP: f32 = 2.0;

/// Corner rounding of small filled marks: a selected tree row, a colour
/// swatch.
pub const MARK_ROUNDING: f32 = 2.0;

/// Padding inside a highlighted box, so its fill reads as a surface rather
/// than as ink spilled behind the text.
pub const HIGHLIGHT_PAD: i8 = 10;

/// Corner rounding for highlighted boxes.
pub const HIGHLIGHT_ROUNDING: u8 = 6;

// ---- The settings window's columns ------------------------------------

/// Width of the settings window's navigation tree, and of the notation
/// legend on the other side of the detail pane.
pub const NAV_WIDTH: f32 = 220.0;
pub const LEGEND_WIDTH: f32 = 240.0;

/// Width of the comment column in an editable rule table. Fixed, so the
/// output box beside it takes what a wide window has to spare and the
/// comment still has room to be read in a narrow one.
pub const EDIT_COMMENT_WIDTH: f32 = 150.0;

/// Columns and boxes of the editable tables. Each box is its column less the
/// cells' own padding.
pub const EDIT_APP_COLUMN: f32 = 280.0;
pub const EDIT_APP_BOX: f32 = 260.0;
pub const EDIT_RULE_COLUMN: f32 = 180.0;
/// One key combination: a rule's input, a recording key.
pub const EDIT_KEY_BOX: f32 = 160.0;

/// The other boxes: a keymap's name, the IME trigger keys (a list of
/// combinations), and a `#rrggbb`.
pub const EDIT_NAME_BOX: f32 = 240.0;
pub const EDIT_TRIGGERS_BOX: f32 = 220.0;
pub const EDIT_COLOR_BOX: f32 = 100.0;

/// The square showing the colour a `#rrggbb` box resolves to.
pub const SWATCH_SIZE: f32 = 18.0;

/// A read-only table's column never grows past this to fit its widest cell;
/// a longer cell folds instead. Without a limit one long exe path would push
/// the comment column off the pane.
pub const MAX_COLUMN_WIDTH: f32 = 360.0;
/// Added to a measured column: a cell exactly as wide as its text can still
/// fold its last character.
pub const COLUMN_SLACK: f32 = 2.0;
/// The least a column of each read-only table takes, so short tables line up
/// with long ones.
pub const APP_COLUMN_MIN: f32 = 180.0;
pub const RULE_COLUMN_MIN: f32 = 120.0;
pub const SETTING_COLUMN_MIN: f32 = 110.0;

/// The `C-` column of the notation legend.
pub const NOTATION_PREFIX_WIDTH: f32 = 60.0;

/// Width of a numeric setting's slider.
pub const SLIDER_WIDTH: f32 = 220.0;

/// Width of the key-name reference behind the `?` buttons.
pub const KEY_HELP_WIDTH: f32 = 360.0;
/// Its first column, which says what kind of keys the row lists.
pub const KEY_HELP_LABEL_WIDTH: f32 = 96.0;

/// Height of the upright rules between the status bar's entries.
pub const STATUS_RULE_HEIGHT: f32 = 14.0;

// ---- The log window's rows ----------------------------------------------

/// Height of one line of the log. Fixed, because the list lays every row
/// out from the measurement of one: a row that came out taller would push
/// everything below it out of place.
pub const LOG_ROW_HEIGHT: f32 = 20.0;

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

// ---- Colours: how far one tone leans toward another ---------------------
//
// Each is the strength of the second colour over the first, 0 to 1.

/// How far a window's chrome — a header or footer band — is pushed from the
/// window background toward the text colour. Just enough to read as a band rather than as part of the
/// content — the windows had too many hairlines already, so the separation
/// is carried by tone instead of by a rule.
pub const CHROME_FILL_LERP: f32 = 0.05;

/// How far a highlighted box's fill is pushed from the panel background
/// toward the text colour. Enough to read as a distinct surface, not so far
/// that it competes with the tables around it.
pub const HIGHLIGHT_FILL_LERP: f32 = 0.10;

/// How far the edit-mode header leans toward the warning colour: enough to
/// say "this is not the ordinary window", not enough to shout (v0.4 screen
/// design §2.4).
pub const EDIT_MODE_LERP: f32 = 0.12;

/// The footer's confirmation/validation bands lean further — they are asking
/// for a decision.
pub const WARN_BAND_LERP: f32 = 0.18;

/// How far the navigation tree's selected row is pushed toward the text
/// colour: a quiet grey, like Explorer's selection, not an accent colour
/// (owner decision 2026-07-22).
pub const NAV_SELECTION_LERP: f32 = 0.14;
/// The row under the pointer, one step quieter than the selection.
pub const NAV_HOVER_LERP: f32 = 0.07;

/// Zebra striping for a table's body rows: barely there, enough for the eye
/// to stay on a row across a wide table.
pub const TABLE_STRIPE_LERP: f32 = 0.03;

// ---- Overlay panels (Win32/GDI) -----------------------------------------

// The macro-recording banner (`macro_record/banner.rs`) and the IME
// indicator (`ime_indicator/overlay.rs`) are layered GDI windows.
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
