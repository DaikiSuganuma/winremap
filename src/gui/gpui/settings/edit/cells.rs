//! What the editable panes are made of: boxes, rows, tables, and the cell
//! that reads key notation back.

use gpui::{App, Context, Div, Entity, FontWeight, Window, div, prelude::*, px};
use gpui_component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    input::{Input, InputState},
};

use crate::gui::config_window::fields::Field;
use crate::gui::config_window::notation::{Notation, NotationCheck, check_notation};
use crate::gui::gpui::look;
use crate::gui::gpui::settings::SettingsWindow;
use crate::gui::gpui::settings::parts::{Labels, icon};
use crate::gui::icons::Icon;
use crate::theme::{self, CELL_PAD};

impl SettingsWindow {
    /// A key-notation edit cell: the box — warn-bordered when invalid — with
    /// its reading (ⓘ) or the problem (⚠) directly beneath (screen design
    /// §6).
    #[allow(clippy::too_many_arguments)] // One cell, seven facts about it; a struct would only rename them.
    pub(super) fn notation_cell(
        &mut self,
        labels: &Labels,
        field: Field,
        kind: Notation,
        text: &str,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let input = self.text_input(field, window, cx);
        let theme = cx.theme();
        let check = check_notation(kind, text);
        let invalid = matches!(check, Some(NotationCheck::Invalid(_)));
        let feedback = match check {
            Some(NotationCheck::Valid(reading)) => Some(
                div()
                    .text_size(px(theme::FEEDBACK_TEXT))
                    .text_color(theme.muted_foreground)
                    .child(labels.text(format!("\u{24d8} {reading}"))),
            ),
            Some(NotationCheck::Invalid(reason)) => Some(
                div()
                    .text_size(px(theme::FEEDBACK_TEXT))
                    .text_color(theme.warning)
                    .child(labels.text(format!("\u{26a0} {reason}"))),
            ),
            None => None,
        };
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .when(width <= 0.0, |cell| cell.w_full())
            .child(boxed(&input, width, invalid, cx))
            .children(feedback)
    }
}

/// The TOML key beside a friendly label, so the window doubles as a map back
/// to the file.
pub(super) fn key_label(labels: &Labels, key: &str, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(cx.theme().mono_font_size)
        .text_color(cx.theme().muted_foreground)
        .child(labels.text(key.to_owned()))
}

/// "label  key" at the head of one setting's row; the control follows.
pub(super) fn setting_row(labels: &Labels, label: &str, key: &str, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(labels.text(label.to_owned()))
        .child(key_label(labels, key, cx))
}

/// A text box of a set width, in the monospace face: everything typed into
/// this window is something that goes into the file.
pub(super) fn mono_box(input: &Entity<InputState>, width: f32, cx: &App) -> Div {
    boxed(input, width, false, cx)
}

/// The same, with the warning border a value that does not parse gets.
pub(super) fn boxed(input: &Entity<InputState>, width: f32, invalid: bool, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        // A width of zero means "as wide as the column", for the one column
        // of a table that takes what the others leave.
        .map(|frame| {
            if width > 0.0 {
                frame.w(px(width)).flex_none()
            } else {
                frame.w_full()
            }
        })
        .font_family(theme.mono_font_family.clone())
        .rounded(theme.radius)
        .when(invalid, |frame| {
            frame.border_1().border_color(theme.warning)
        })
        .child(Input::new(input))
}

/// A small icon-only button with its meaning in a tooltip.
pub(super) fn tool_button(id: &'static str, mark: Icon, hint: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon(mark))
        .tooltip(hint)
}

/// The per-row delete at the end of an editable row.
pub(super) fn row_delete(id: impl Into<gpui::ElementId>) -> Button {
    Button::new(id).ghost().small().icon(icon(Icon::Close))
}

/// The frame and header band of an editable table, in the read-only table's
/// look. A column with a width is that wide; one without takes the rest.
pub(super) fn edit_table(columns: &[(&str, Option<f32>)], labels: &Labels, cx: &App) -> Div {
    let theme = cx.theme();
    let mut header = div()
        .flex()
        .bg(theme.foreground)
        .text_color(theme.background)
        .font_weight(FontWeight::BOLD);
    for (title, width) in columns {
        header = header.child(
            edit_slot(*width)
                .children((!title.is_empty()).then(|| labels.text((*title).to_owned()))),
        );
    }
    div()
        .flex()
        .flex_col()
        .border_1()
        .border_color(theme.border)
        .child(header)
}

pub(super) fn edit_row(index: usize, cx: &App) -> Div {
    div()
        .flex()
        .items_start()
        .when(index.is_multiple_of(2), |row| {
            row.bg(look::table_stripe(cx.theme()))
        })
}

pub(super) fn edit_slot(width: Option<f32>) -> Div {
    let slot = div()
        .px(px(f32::from(CELL_PAD) * 2.0))
        .py(px(f32::from(CELL_PAD)));
    match width {
        Some(width) => slot.flex_none().w(px(width)),
        None => slot.flex_1().min_w_0(),
    }
}
