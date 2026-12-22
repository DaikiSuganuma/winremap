//! The settings window (ADR 0089).
//!
//! Only the drawing is here. The window's state and everything it *does* —
//! which entry is selected, reading the comments, the file list, the draft,
//! saving — is `gui::config_window`'s [`ConfigWindow`], which names no
//! toolkit (ADR 0093).
//!
//! * `header` — the address bar, with the edit / save / revert buttons
//! * `panes` — the tree, the breadcrumb, the read-only panes, the legend
//! * `edit` — edit mode: the draft's boxes, sliders and footer band
//! * `parts` — the table and the other primitives

mod edit;
mod header;
mod panes;
mod parts;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use gpui::{Context, Div, Pixels, Render, Task, Window, div, prelude::*, px};
use gpui_component::{ActiveTheme as _, scroll::ScrollableElement as _};

use super::look;
use crate::gui::config_window::{ConfigWindow, Selection, rows};
use crate::i18n;
use crate::theme;
use parts::Labels;
use winremap::config::draft::FileStamp;
use winremap::keymap::RemapTable;

/// How often the window looks at what it shows from outside itself. The live
/// table, the status line and the files in the folder all change on other
/// threads; this compares a few values and redraws when one of them moved.
const POLL_INTERVAL: Duration = Duration::from_millis(250);

pub struct SettingsWindow {
    state: ConfigWindow,
    /// What the last drawing was made from; see [`Shown`].
    shown: Option<Shown>,
    /// The address bar's folder path as last laid out, and the empty stretch
    /// at the end of that row. Together they are the room the path may take:
    /// it is the one thing in the row with no bound on its length and is
    /// shortened to fit, and how much room there is is only known once the
    /// row has been laid out — so these are one frame old (see `header`).
    path_width: Pixels,
    spare_width: Pixels,
    /// Edit mode's boxes and sliders; see `edit`.
    inputs: edit::Inputs,
    /// Dropped with the window, which is what stops the polling.
    _poll: Task<()>,
}

/// Everything outside the window that changes what it draws. Compared, never
/// used: when it differs from last time, the window draws again.
#[derive(PartialEq)]
struct Shown {
    /// Identifies the live table (ADR 0003). Never dereferenced.
    table: Option<usize>,
    config: std::path::PathBuf,
    loaded: Option<FileStamp>,
    status: String,
    recorded: String,
}

impl Shown {
    fn now() -> Self {
        Self {
            table: crate::hook::REMAP_TABLE
                .load()
                .as_ref()
                .map(|table| Arc::as_ptr(table) as usize),
            config: crate::gui::active_config_path(),
            loaded: crate::gui::loaded_stamp(),
            status: crate::gui::status(),
            recorded: rows::recorded_macro_text(),
        }
    }
}

impl SettingsWindow {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // The title bar's close button with an unsaved draft: the close
        // turns into a question in the footer instead (screen design §7.3).
        let this = cx.entity().downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            this.update(cx, |this, cx| {
                let asked = this.state.intercept_close();
                if asked {
                    cx.notify();
                }
                !asked
            })
            .unwrap_or(true)
        });

        let poll = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL_INTERVAL).await;
                // The window is closing; see the same line in `log_window`.
                if !crate::gui::CONFIG_OPEN.load(Ordering::SeqCst) {
                    break;
                }
                let alive = this.update(cx, |this, cx| {
                    let path = crate::gui::active_config_path();
                    // Follows the active file's folder, which the address
                    // bar can change; a no-op while it stays put.
                    crate::gui::watch::sync(true, path.parent());
                    // Asked first and on its own: it is what consumes the
                    // folder watch's cue, and must run even when something
                    // else already called for a redraw.
                    let folder_changed = this.state.files.refresh(&path);
                    if folder_changed || this.shown.as_ref() != Some(&Shown::now()) {
                        cx.notify();
                    }
                    this.tick_capture(cx);
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        // The folder watch lives exactly as long as the window (ADR 0051).
        crate::gui::watch::sync(true, crate::gui::active_config_path().parent());
        Self {
            state: ConfigWindow::default(),
            shown: None,
            path_width: px(0.0),
            spare_width: px(0.0),
            inputs: edit::Inputs::default(),
            _poll: poll,
        }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        crate::gui::watch::sync(false, None);
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let texts = i18n::t();
        let path = crate::gui::active_config_path();
        // A snapshot for the whole drawing: the hook may swap the table at
        // any moment (ADR 0003), and the list and the detail pane have to
        // agree.
        let table = crate::hook::REMAP_TABLE.load_full();
        self.shown = Some(Shown::now());
        self.state.sync_comments(table.as_ref(), &path);
        self.state.files.refresh(&path);

        let labels = Labels::default();
        let header = header::address_bar(self, &labels, &path, window, cx);
        let status = status_bar(&labels, cx);
        let pad = px(f32::from(theme::PANEL_PAD));

        let footer = self.footer(&labels, cx);
        let body = match table {
            // Edit mode shows the draft, whatever the live table is — or is
            // not.
            _ if self.state.edit.is_some() => self.edit_body(&labels, window, cx),
            None => div()
                .flex_1()
                .p(pad)
                .child(labels.text(texts.config_window_no_config)),
            Some(table) => self.body(&labels, &table, window, cx),
        };

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(header)
            .child(body)
            // Above the status bar: a question about the draft belongs
            // next to the draft, not under the window's furniture.
            .children(footer)
            .child(status)
    }
}

impl SettingsWindow {
    /// The three columns under the address bar: the tree, the detail pane,
    /// and — beside a rule list only — the notation legend.
    fn body(
        &mut self,
        labels: &Labels,
        table: &RemapTable,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let pad = px(f32::from(theme::PANEL_PAD));
        let selection = self.state.selection;
        let border = cx.theme().border;

        let tree = div()
            .w(px(theme::NAV_WIDTH))
            .flex_none()
            .h_full()
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .size_full()
                    .px(pad)
                    .overflow_y_scrollbar()
                    .child(panes::nav_list(selection, labels, table, cx)),
            );

        let detail = match selection {
            // The table can shrink under us on a reload; fall back to the
            // general page rather than panicking on the index.
            Selection::Keymap(index) if table.keymaps.get(index).is_some() => panes::keymap_pane(
                labels,
                table,
                index,
                &table.keymaps[index],
                self.state.comments.keymap(index),
                window,
                cx,
            ),
            _ => panes::general_pane(labels, table, &self.state.comments, window, cx),
        };
        let centre = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(pad)
            .child(panes::breadcrumb(labels, table, selection, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(div().size_full().overflow_y_scrollbar().child(detail)),
            );

        // Only alongside a rule list, the one thing it explains — on the
        // general page it would be a legend for nothing. Explorer's details
        // pane behaves the same way.
        let legend = self.state.shows_rules(table).then(|| {
            div()
                .w(px(theme::LEGEND_WIDTH))
                .flex_none()
                .h_full()
                .border_l_1()
                .border_color(border)
                .child(
                    div()
                        .size_full()
                        .px(pad)
                        .overflow_y_scrollbar()
                        .child(panes::notation_help(labels, cx)),
                )
        });

        div()
            .flex()
            .flex_1()
            // Without this a flex child refuses to be shorter than its
            // content, and the panes would never need to scroll.
            .min_h_0()
            .child(tree)
            .child(centre)
            .children(legend)
    }
}

/// The permanent bottom band (v0.4 screen design §5): the version — its one
/// home in this window (owner decision 2026-07-22) — when this run started,
/// and the last thing that happened.
fn status_bar(labels: &Labels, cx: &gpui::App) -> Div {
    let texts = i18n::t();
    let theme = cx.theme();
    let rule = || div().w(px(1.0)).h(px(14.0)).bg(theme.border);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .p(px(f32::from(theme::PANEL_PAD)))
        .bg(look::chrome_fill(theme))
        .child(parts::weak(
            labels,
            format!("{} v{}", texts.app_name, env!("CARGO_PKG_VERSION")),
            cx,
        ))
        .child(rule())
        .child(parts::weak(
            labels,
            i18n::status_started(&crate::gui::started_at()),
            cx,
        ))
        .child(rule())
        .children({
            // Empty until something has happened; an empty label is not one.
            let status = crate::gui::status();
            (!status.is_empty()).then(|| labels.text(status))
        })
}
