//! The tray's "Show log" window, on gpui (ADR 0089). The egui one is the
//! second half of `log.rs`; this replaces it under the `gpui-gui` feature.
//!
//! Only the drawing lives here. The buffer, what a line is, what the controls
//! do and what they leave in the log are `log.rs`'s, shared by both windows,
//! so the two cannot come to disagree about anything but looks.
//!
//! How it differs from the egui window:
//!
//! * It keeps a copy of the visible lines and replaces it when the buffer's
//!   revision moves, rather than locking the buffer on every frame. gpui
//!   draws when something changed, not continuously, so there is no "every
//!   frame" to do it on.
//! * The buttons carry no icons yet. Whether the windows keep their icons is
//!   part of the look, which the v2.0 plan leaves for G3 and G5.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    ClipboardItem, Context, Div, ElementId, Hsla, ListHorizontalSizingBehavior, Render,
    SharedString, Task, UniformListScrollHandle, Window, div, prelude::*, px, text, uniform_list,
};
use gpui_component::{ActiveTheme as _, button::Button, checkbox::Checkbox, scroll::Scrollbar};

use super::log::{Kind, Row, view};
use crate::i18n;
use crate::theme::{self, gpui_windows as look};

/// How often the window looks for new lines while it is up. Lines are
/// produced by other threads; this only compares a counter, and the window is
/// redrawn when the counter moved.
const POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(super) struct LogWindow {
    scroll: UniformListScrollHandle,
    /// The lines on screen, shared with the list's row callback.
    rows: Rc<[Row]>,
    /// The buffer revision and the checkbox state `rows` was built from.
    drawn: Option<(u64, bool)>,
    /// The row with the longest text. The list takes its width from one row,
    /// and it has to be this one for a long macro line to scroll sideways
    /// rather than be cut off.
    widest: usize,
    /// Dropped with the window, which is what stops the polling.
    _poll: Task<()>,
}

impl LogWindow {
    pub(super) fn new(cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                // The window is closing: nothing is left to redraw, and a
                // timer that outlived its window would keep waking the
                // thread ten times a second for nobody.
                if !super::log::is_open() {
                    break;
                }
                let alive = this.update(cx, |this, cx| {
                    if this.drawn.map(|(revision, _)| revision) != Some(view::revision()) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            scroll: UniformListScrollHandle::new(),
            rows: Rc::from(Vec::new()),
            drawn: None,
            widest: 0,
            _poll: poll,
        }
    }

    /// Replaces the copy of the lines if the buffer or the view changed.
    fn refresh(&mut self, detailed: bool) {
        // Read before the lines: a line that arrives in between is then drawn
        // now and again on the next tick, never missed.
        let now = (view::revision(), detailed);
        if self.drawn == Some(now) {
            return;
        }
        // Asked before the lines change: "was the reader at the end" is a
        // question about what they were looking at. A list too short to
        // scroll counts as at the end.
        let at_end = self.scroll.is_scrolled_to_end().unwrap_or(true);
        let rows = view::rows(detailed);
        self.widest = rows
            .iter()
            .enumerate()
            .max_by_key(|(_, row)| row.text.len())
            .map_or(0, |(i, _)| i);
        self.rows = Rc::from(rows);
        self.drawn = Some(now);
        // Sticks to the newest line unless the reader scrolled up to read
        // history — the same rule the egui window had.
        if view::follow_tail() && at_end {
            self.scroll.scroll_to_bottom();
        }
    }
}

impl Render for LogWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texts = i18n::t();
        let detailed = view::detailed();
        self.refresh(detailed);

        let theme = cx.theme();
        let weak = look::log_weak_text(theme);
        let strong = look::log_text(theme);
        let band = look::chrome_fill(theme);
        let pad = px(f32::from(theme::PANEL_PAD));

        // Reading the log is the point of this window, so the top holds only
        // what changes how it reads. The two commands live at the bottom, out
        // of the way of the newest line (owner decision 2026-07-21).
        let controls = div()
            .flex()
            .flex_none()
            .items_center()
            // Two checkboxes in a row read as one control with two
            // checkmarks; the gap says they are separate questions.
            .gap(px(theme::LOG_CONTROL_GAP))
            .p(pad)
            .bg(band)
            .child(
                Checkbox::new("follow")
                    .label(texts.log_window_follow)
                    .checked(view::follow_tail())
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        view::set_follow_tail(*on);
                        // Ticking it is asking for the newest line, wherever
                        // the list was scrolled to.
                        if *on {
                            this.scroll.scroll_to_bottom();
                        }
                        cx.notify();
                    })),
            )
            .child(
                Checkbox::new("detailed")
                    .label(texts.log_window_detailed)
                    .tooltip(texts.log_window_detailed_hint)
                    .checked(detailed)
                    .on_click(cx.listener(|_, on: &bool, _, cx| {
                        view::set_detailed(*on);
                        cx.notify();
                    })),
            );

        let actions = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(pad)
            .p(pad)
            .bg(band)
            .child(
                Button::new("clear")
                    .label(texts.log_window_clear)
                    .on_click(cx.listener(|_, _, _, cx| {
                        view::clear();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("copy")
                    .label(texts.log_window_copy)
                    .on_click(cx.listener(|_, _, _, cx| {
                        if let Some(text) = view::copy_text(view::detailed()) {
                            cx.write_to_clipboard(ClipboardItem::new_string(text));
                        }
                        cx.notify();
                    })),
            );

        let rows = self.rows.clone();
        let list = uniform_list("log-rows", rows.len(), move |range, _, _| {
            range
                .map(|i| draw_row(i, &rows[i], weak, strong))
                .collect::<Vec<_>>()
        })
        .track_scroll(&self.scroll)
        // A long macro line scrolls sideways rather than wrapping. Wrapping
        // would cost the column alignment that makes the detailed view
        // readable, and the list needs every row to be one row tall.
        .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
        .with_width_from_item(Some(self.widest))
        .size_full();

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(controls)
            .child(
                div()
                    .relative()
                    .flex_1()
                    // Without this a flex child refuses to be shorter than
                    // its content, and the list would never need to scroll.
                    .min_h_0()
                    .px(pad)
                    // Monospace so the key names align down the page.
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size)
                    .child(list)
                    .child(Scrollbar::new(&self.scroll)),
            )
            .child(actions)
    }
}

/// One row: when it happened, what kind of line it is, and what it says.
///
/// The three columns are what the flat list was missing. A reader could not
/// tell that the two halves of a remap — the target's press and its release —
/// happened at different moments, because nothing on the line said when.
fn draw_row(i: usize, row: &Row, weak: Hsla, strong: Hsla) -> Div {
    let (tag_color, text_color) = match row.kind {
        Kind::Note | Kind::Action | Kind::Decision => (
            if row.kind == Kind::Decision {
                weak
            } else {
                strong
            },
            strong,
        ),
        Kind::Detail => (weak, weak),
    };
    let landmark = matches!(row.kind, Kind::Note | Kind::Action);
    let line = div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(look::LOG_ROW_HEIGHT))
        .gap(px(theme::LOG_COLUMN_GAP))
        .whitespace_nowrap()
        .when(landmark, |line| line.font_weight(look::LOG_LANDMARK_WEIGHT));
    // A note is a section marker — the session banner, the hint. It spans
    // from the left edge instead of sitting in the message column, which is
    // what makes it read as a break in the traffic.
    let line = if row.kind == Kind::Note {
        line
    } else {
        line.child(cell(
            ("at", i),
            theme::LOG_TIME_WIDTH,
            row.at.clone().into(),
            weak,
        ))
        .child(cell(
            ("tag", i),
            theme::LOG_TAG_WIDTH,
            row.tag.into(),
            tag_color,
        ))
    };
    line.child(
        div()
            .flex_none()
            .text_color(text_color)
            // Small on purpose: it groups the mechanics under their decision
            // without turning the log into a tree.
            .when(row.kind == Kind::Detail, |message| {
                message.pl(px(theme::LOG_DETAIL_INDENT))
            })
            .children(label(("text", i), row.text.clone().into())),
    )
}

/// A fixed-width column, for the two that have to line up down the page. The
/// width holds when the text is blank — a repeated stamp — so the tag beside
/// it does not slide to the left margin.
fn cell(id: impl Into<ElementId>, width: f32, text: SharedString, color: Hsla) -> Div {
    div()
        .w(px(width))
        .flex_none()
        .text_color(color)
        .children(label(id, text))
}

/// Text that assistive technology and the UI tests can read. gpui exposes a
/// string only when it is given an identity, which is what `text!` does; the
/// index in the id keeps the rows apart. Nothing at all for an empty string,
/// so a blanked stamp is not announced as an empty label.
fn label(id: impl Into<ElementId>, text: SharedString) -> Option<gpui::Text> {
    (!text.is_empty()).then(|| text!(id = id, text))
}
