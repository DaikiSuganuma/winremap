//! The footer band of edit mode: what a save attempt found, and the
//! questions that need an answer before anything is lost.

use gpui::{Context, Div, div, prelude::*, px};
use gpui_component::{ActiveTheme as _, button::Button};

use crate::gui::config_window::PendingAction;
use crate::gui::config_window::edit_state::Notice;
use crate::gui::gpui::look;
use crate::gui::gpui::settings::SettingsWindow;
use crate::gui::gpui::settings::parts::Labels;
use crate::i18n;
use crate::theme;

impl SettingsWindow {
    /// The edit-mode footer band: validation results and confirmations
    /// (screen design §6.4/§7). Absent when there is nothing to say.
    pub(in crate::gui::gpui::settings) fn footer(
        &mut self,
        labels: &Labels,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let texts = i18n::t();
        let edit = self.state.edit.as_ref()?;
        if edit.notice.is_none() && edit.issues.is_empty() {
            return None;
        }
        let band = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .p(px(f32::from(theme::PANEL_PAD)))
            .bg(look::warn_band_fill(cx.theme()));
        let ask = |id: &'static str,
                   label: &'static str,
                   action: fn() -> PendingAction,
                   cx: &mut Context<Self>| {
            Button::new(id)
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| this.act(action(), cx)))
        };
        Some(match edit.notice.clone() {
            Some(Notice::ExternalChange) => band
                .child(labels.text(texts.config_external_changed))
                .child(ask(
                    "overwrite",
                    texts.config_overwrite,
                    || PendingAction::Overwrite,
                    cx,
                ))
                .child(ask(
                    "reread",
                    texts.config_reread,
                    || PendingAction::Reread,
                    cx,
                ))
                .child(ask(
                    "cancel",
                    texts.config_cancel,
                    || PendingAction::DismissNotice,
                    cx,
                )),
            Some(Notice::SaveFailed(reason)) => band
                .child(labels.text(i18n::save_failed(&reason)))
                .child(ask(
                    "cancel",
                    texts.config_cancel,
                    || PendingAction::DismissNotice,
                    cx,
                )),
            Some(Notice::ConfirmClose) => band
                .child(labels.text(texts.config_close_confirm))
                .child(ask(
                    "close",
                    texts.config_close,
                    || PendingAction::CloseDiscard,
                    cx,
                ))
                .child(ask(
                    "cancel",
                    texts.config_cancel,
                    || PendingAction::DismissNotice,
                    cx,
                )),
            None => {
                let count = edit.issues.len();
                let issue = edit
                    .issues
                    .get(edit.issue_cursor)
                    .map(|issue| i18n::issues_found(count, &issue.to_string()));
                band.children(issue.map(|issue| labels.text(issue)))
                    .when(count > 1, |band| {
                        band.child(
                            Button::new("next-issue")
                                .label(texts.config_next_issue)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(edit) = this.state.edit.as_mut() {
                                        edit.issue_cursor = (edit.issue_cursor + 1) % count;
                                    }
                                    cx.notify();
                                })),
                        )
                    })
            }
        })
    }
}
