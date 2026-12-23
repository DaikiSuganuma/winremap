//! The primitives every pane is built from, on gpui: text that assistive
//! technology can read, the bordered table with its reverse-coloured header,
//! section headings, and the two kinds of note.

use std::cell::Cell;

use gpui::{
    App, Div, Font, FontWeight, Hsla, Pixels, SharedString, TextRun, Window, div, font, prelude::*,
    px, text,
};
use gpui_component::ActiveTheme as _;

use crate::gui::gpui::look;
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD, NOTE_GAP, SECTION_GAP, SECTION_TEXT};

/// Hands out the identities that make a string visible to UI Automation.
///
/// gpui exposes a piece of text to assistive technology — and so to the UI
/// tests — only when it has an id, and the ids of siblings must differ. The
/// panes are built top to bottom in a fixed order, so a counter is enough:
/// the same text gets the same id on every redraw as long as the pane keeps
/// its shape.
#[derive(Default)]
pub(super) struct Labels(Cell<usize>);

impl Labels {
    pub(super) fn text(&self, text: impl Into<SharedString>) -> gpui::Text {
        let n = self.0.get();
        self.0.set(n + 1);
        text!(id = ("label", n), text.into())
    }
}

pub(super) use crate::gui::gpui::icon;

/// The two faces the panes are set in.
pub(super) struct Faces {
    pub body: Font,
    pub body_size: Pixels,
    pub mono: Font,
    pub mono_size: Pixels,
}

impl Faces {
    pub(super) fn of(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            body: font(theme.font_family.clone()),
            body_size: theme.font_size,
            mono: font(theme.mono_font_family.clone()),
            mono_size: theme.mono_font_size,
        }
    }
}

/// How wide one line of `text` is in `font`. Used where gpui's layout cannot
/// answer on its own: a table column as wide as its widest cell, and a path
/// shortened to the room it has.
pub(super) fn text_width(window: &Window, text: &str, font: &Font, size: Pixels) -> Pixels {
    if text.is_empty() {
        return px(0.0);
    }
    // The shaper takes one line; a cell with a line break in it is measured
    // as if it had none, which is as wide as it can get.
    let line: SharedString = text.replace('\n', " ").into();
    let run = TextRun {
        len: line.len(),
        font: font.clone(),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .shape_line(line, size, &[run], None)
        .width
}

/// How a table cell is set.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    /// Prose: a label, the user's comment.
    Plain,
    /// Something that can be typed into the file.
    Mono,
    /// The key it is typed under — on the page, but not what the eye lands
    /// on.
    MonoWeak,
}

pub(super) struct TableCell {
    text: SharedString,
    tone: Tone,
}

pub(super) fn cell(text: impl Into<SharedString>, tone: Tone) -> TableCell {
    TableCell {
        text: text.into(),
        tone,
    }
}

/// The shared look for every table in this window: a thin border, a
/// reverse-coloured header row, zebra stripes, and room around the text.
///
/// Every column but the last is as wide as its widest cell, the way a grid
/// sizes itself; the last takes what is left and folds. gpui has no grid
/// that sizes columns to their content, so the widths are measured here.
pub(super) fn table(
    labels: &Labels,
    columns: &[&str],
    min_col_width: f32,
    rows: Vec<Vec<TableCell>>,
    window: &Window,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let widths = column_widths(columns, min_col_width, &rows, window, &Faces::of(cx));
    let pad_x = px(f32::from(CELL_PAD) * 2.0);
    let pad_y = px(f32::from(CELL_PAD));
    let slot = |column: usize| {
        let slot = div().px(pad_x).py(pad_y);
        match widths.get(column) {
            Some(width) => slot.flex_none().w(*width + pad_x * 2.0),
            // The last column claims the rest of the row, which is what
            // makes the header a band across the whole table and gives a
            // long comment room to fold into.
            None => slot.flex_1().min_w_0(),
        }
    };

    let mut header = table_header(cx);
    for (column, title) in columns.iter().enumerate() {
        header = header.child(slot(column).children(label_or_nothing(labels, *title)));
    }

    let mut body = table_frame(header, cx);
    for (index, row) in rows.into_iter().enumerate() {
        let mut line = table_line(index, cx);
        for (column, cell) in row.into_iter().enumerate() {
            let slot = match cell.tone {
                Tone::Plain => slot(column),
                Tone::Mono => slot(column)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size),
                Tone::MonoWeak => slot(column)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size)
                    .text_color(theme.muted_foreground),
            };
            line = line.child(slot.children(label_or_nothing(labels, cell.text)));
        }
        body = body.child(line);
    }
    body
}

/// The width of every column but the last: its widest cell, within bounds.
fn column_widths(
    columns: &[&str],
    min_col_width: f32,
    rows: &[Vec<TableCell>],
    window: &Window,
    faces: &Faces,
) -> Vec<Pixels> {
    let last = columns.len().saturating_sub(1);
    let bold = faces.body.clone().bold();
    (0..last)
        .map(|column| {
            let mut width = text_width(window, columns[column], &bold, faces.body_size);
            for row in rows {
                let Some(cell) = row.get(column) else {
                    continue;
                };
                let (face, size) = match cell.tone {
                    Tone::Plain => (&faces.body, faces.body_size),
                    Tone::Mono | Tone::MonoWeak => (&faces.mono, faces.mono_size),
                };
                width = width.max(text_width(window, &cell.text, face, size));
            }
            (width + px(theme::COLUMN_SLACK)).clamp(px(min_col_width), px(theme::MAX_COLUMN_WIDTH))
        })
        .collect()
}

/// The reverse-coloured header band of a table, editable or not. Its text
/// takes the window's background colour, which is what "reversed" means here
/// — and it follows the light/dark theme for free.
pub(super) fn table_header(cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .bg(theme.foreground)
        .text_color(theme.background)
        .font_weight(FontWeight::BOLD)
}

/// The border around a table, with its header in place.
pub(super) fn table_frame(header: Div, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(cx.theme().border)
        .child(header)
}

/// One row of a table, striped by its position.
pub(super) fn table_line(index: usize, cx: &App) -> Div {
    div().flex().when(index.is_multiple_of(2), |line| {
        line.bg(look::table_stripe(cx.theme()))
    })
}

/// An empty cell is no label at all, so it is not announced as one.
fn label_or_nothing(labels: &Labels, text: impl Into<SharedString>) -> Option<gpui::Text> {
    let text = text.into();
    (!text.is_empty()).then(|| labels.text(text))
}

/// Sections are separated by whitespace alone: the pane had collected enough
/// horizontal rules — table borders, dividers — that they stopped reading as
/// structure and started reading as clutter (owner decision 2026-07-21). The
/// gap is doubled to carry the break the line used to.
pub(super) fn section(labels: &Labels, mark: Icon, title: &str, key: &str, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .gap_2()
        .mt(px(SECTION_GAP * 2.0))
        .mb(px(f32::from(CELL_PAD)))
        .child(icon(mark).size(px(SECTION_TEXT)))
        .child(
            div()
                .text_size(px(SECTION_TEXT))
                .font_weight(FontWeight::BOLD)
                .child(labels.text(title.to_owned())),
        )
        .when(!key.is_empty(), |heading| {
            heading.child(
                div()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size)
                    .text_color(theme.muted_foreground)
                    .child(labels.text(key.to_owned())),
            )
        })
}

/// A line in WinRemap's own words, marked so it is never mistaken for the
/// user's comment. [`note`] shows the latter.
pub(super) fn own_note(labels: &Labels, text: &str) -> Div {
    div()
        .mt(px(NOTE_GAP))
        .child(labels.text(format!("{} {text}", i18n::t().note_marker)))
}

/// The comment the user wrote on that line, if any, kept clear of the list it
/// introduces so the two do not read as one block.
///
/// Shown without the `#`: it is a note here, not a line of TOML (owner
/// feedback 2026-07-26).
pub(super) fn note(labels: &Labels, comment: Option<&str>, cx: &App) -> Option<Div> {
    comment.map(|comment| {
        div()
            .pl(px(theme::NAV_INDENT))
            .mb(px(NOTE_GAP))
            .text_color(cx.theme().muted_foreground)
            .child(labels.text(comment.to_owned()))
    })
}

/// Text set one step back: there to be found, not to be read first.
pub(super) fn weak(labels: &Labels, text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_color(cx.theme().muted_foreground)
        .child(labels.text(text))
}
