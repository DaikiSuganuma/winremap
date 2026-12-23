//! The navigation tree and the breadcrumb of edit mode: the viewer's rows over
//! the draft, plus the controls that add, delete and reorder keymaps.

use gpui::{App, Context, Div, FontWeight, div, prelude::*, px};
use gpui_component::{ActiveTheme as _, Disableable as _};

use super::cells::tool_button;
use crate::gui::config_window::Selection;
use crate::gui::config_window::labels::keymap_draft_label;
use crate::gui::gpui::settings::parts::{Labels, icon, weak};
use crate::gui::gpui::settings::{SettingsWindow, panes};
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD, NOTE_GAP};
use winremap::config::draft::ConfigDraft;

impl SettingsWindow {
    /// The navigation tree in edit mode: the same rows over the draft, plus
    /// the keymap add/delete/reorder controls (screen design §3.1).
    pub(super) fn edit_nav(
        &mut self,
        labels: &Labels,
        draft: &ConfigDraft,
        selected: Option<usize>,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        let mut list = div()
            .flex()
            .flex_col()
            .pt(px(4.0))
            .child(panes::nav_row(
                "nav-general",
                selected.is_none(),
                false,
                Icon::Gear,
                texts.config_general.into(),
                Selection::General,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .mt(px(8.0))
                    .pl(px(6.0))
                    .h(px(theme::NAV_ROW_HEIGHT))
                    .font_weight(FontWeight::BOLD)
                    .child(icon(Icon::Keyboard))
                    .child(labels.text(texts.config_keymaps)),
            );
        if draft.keymaps.is_empty() {
            list = list.child(weak(labels, texts.config_no_keymaps, cx));
        }
        for (index, keymap) in draft.keymaps.iter().enumerate() {
            list = list.child(panes::nav_row(
                ("nav-keymap", index),
                selected == Some(index),
                true,
                Icon::Apps,
                keymap_draft_label(keymap).into(),
                Selection::Keymap(index),
                cx,
            ));
        }
        let count = draft.keymaps.len();
        // Only a selected keymap can be deleted or moved; General and the
        // heading are not list entries.
        list.child(
            div()
                .flex()
                .gap_1()
                .mt(px(NOTE_GAP))
                .child(
                    tool_button("keymap-add", Icon::Plus, texts.config_keymap_add).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.reshape(cx, |edit, selection| edit.add_keymap(selection));
                        }),
                    ),
                )
                .child(
                    tool_button("keymap-remove", Icon::Dash, texts.config_keymap_remove)
                        .disabled(selected.is_none())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |edit, selection| {
                                edit.remove_keymap(index, selection);
                            });
                        })),
                )
                .child(
                    tool_button("keymap-up", Icon::ArrowUp, texts.config_move_up)
                        .disabled(!selected.is_some_and(|index| index > 0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |edit, selection| {
                                edit.move_keymap_up(index, selection);
                            });
                        })),
                )
                .child(
                    tool_button("keymap-down", Icon::ArrowDown, texts.config_move_down)
                        .disabled(!selected.is_some_and(|index| index + 1 < count))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |edit, selection| {
                                edit.move_keymap_down(index, selection);
                            });
                        })),
                ),
        )
    }
}

/// The edit-mode breadcrumb: the same crumbs over the draft, with the
/// editing banner at the right end (screen design §4.1) — the header colour
/// says it, this spells it out.
pub(super) fn breadcrumb_edit(
    labels: &Labels,
    draft: &ConfigDraft,
    shown: Option<usize>,
    cx: &App,
) -> Div {
    let texts = i18n::t();
    let crumbs = div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .pt(px(f32::from(CELL_PAD)))
        .child(weak(labels, texts.config_breadcrumb_root, cx))
        .child(weak(labels, ">", cx));
    let crumbs = match shown {
        Some(index) => crumbs
            .child(weak(labels, texts.config_keymaps, cx))
            .child(weak(labels, ">", cx))
            .child(labels.text(keymap_draft_label(&draft.keymaps[index]))),
        None => crumbs.child(labels.text(texts.config_general)),
    };
    // The banner gives way first: in a narrow window it is cut short rather
    // than laid over the legend beside the pane.
    crumbs
        .w_full()
        .overflow_hidden()
        .child(div().flex_1())
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(cx.theme().warning)
                .child(labels.text(texts.config_edit_notice)),
        )
}
