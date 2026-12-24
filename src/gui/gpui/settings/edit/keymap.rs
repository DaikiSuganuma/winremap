//! The editable detail pane of one keymap: its name, the applications it is
//! for, and its rules.

use std::time::Instant;

use gpui::{Context, Div, Window, div, prelude::*, px};
use gpui_component::{Disableable as _, button::Button};

use super::cells::{edit_row, edit_slot, edit_table, key_label, mono_box, row_delete};
use super::help::key_names_help;
use crate::gui::config_window::edit_state::{AppList, EditState};
use crate::gui::config_window::fields::Field;
use crate::gui::config_window::notation::Notation;
use crate::gui::gpui::settings::SettingsWindow;
use crate::gui::gpui::settings::parts::{Labels, icon, own_note, section};
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD};
use winremap::config::draft::KeymapDraft;

impl SettingsWindow {
    /// The keymap detail pane, editable (screen design §4.3). The section
    /// order and headings are the viewer's; only the cells become inputs.
    pub(super) fn keymap_edit_pane(
        &mut self,
        labels: &Labels,
        index: usize,
        keymap: &KeymapDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        // The same rule the viewer applies, read from the draft's own strings.
        let all_apps = keymap.application.iter().any(|app| app == "*");
        let name = self.text_input(Field::Name(index), window, cx);

        let mut pane = div()
            .flex()
            .flex_col()
            .pt(px(theme::PANE_TOP_GAP))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(labels.text(texts.config_field_name))
                    .child(key_label(labels, "name", cx))
                    .child(mono_box(&name, theme::EDIT_NAME_BOX, cx)),
            )
            .child(section(
                labels,
                Icon::Apps,
                texts.config_field_apps,
                "application",
                cx,
            ))
            .child(self.string_table(
                labels,
                keymap.application.len(),
                move |i| Field::App(index, i),
                move |edit, i| edit.remove_app(index, AppList::Apps, i),
                window,
                cx,
            ));
        // With "*" on the list every application already matches, so adding
        // one, capturing one, or asking for "*" again all say nothing — the
        // buttons go rather than sit there inert (owner decision 2026-07-26).
        // Removing the "*" row brings them back.
        if !all_apps {
            pane = pane.child(self.app_buttons(index, cx));
        }
        pane = pane.child(own_note(labels, texts.config_apps_case_note));

        // Exclusions only mean anything against "*".
        if all_apps {
            pane = self.exclude_rows(pane, labels, index, keymap, window, cx);
        }

        pane.child(section(
            labels,
            Icon::Rules,
            texts.config_rules,
            "[keymap.remap]",
            cx,
        ))
        .child(self.rules_table(labels, index, keymap, window, cx))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .flex_wrap()
                .mt(px(f32::from(CELL_PAD)))
                .child(
                    Button::new("rule-add")
                        .icon(icon(Icon::Plus))
                        .label(texts.config_add_rule)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reshape(cx, |edit, _| edit.add_rule(index));
                        })),
                )
                .child(key_names_help("key-names-rules")),
        )
        .child(div().h(px(theme::SECTION_GAP)))
    }

    /// The ways to add to the keymap's applications.
    fn app_buttons(&mut self, index: usize, cx: &mut Context<Self>) -> Div {
        let texts = i18n::t();
        div()
            .flex()
            .gap_2()
            .flex_wrap()
            .mt(px(f32::from(CELL_PAD)))
            .child(
                Button::new("app-add")
                    .icon(icon(Icon::Plus))
                    .label(texts.config_add_app)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reshape(cx, |edit, _| edit.add_app(index, AppList::Apps));
                    })),
            )
            .child(self.capture_button("app-capture", index, AppList::Apps, cx))
            .child(
                Button::new("app-all")
                    .icon(icon(Icon::Apps))
                    .label(texts.config_target_all_apps)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.reshape(cx, |edit, _| edit.target_all_apps(index));
                    })),
            )
    }

    /// The applications a keymap for everything leaves out.
    fn exclude_rows(
        &mut self,
        pane: Div,
        labels: &Labels,
        index: usize,
        keymap: &KeymapDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        pane.child(section(
            labels,
            Icon::Exclude,
            texts.config_field_exclude,
            "exclude",
            cx,
        ))
        .child(self.string_table(
            labels,
            keymap.exclude.len(),
            move |i| Field::Exclude(index, i),
            move |edit, i| edit.remove_app(index, AppList::Exclude, i),
            window,
            cx,
        ))
        .child(
            div()
                .flex()
                .gap_2()
                .flex_wrap()
                .mt(px(f32::from(CELL_PAD)))
                .child(
                    Button::new("exclude-add")
                        .icon(icon(Icon::Plus))
                        .label(texts.config_add_app)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.reshape(cx, |edit, _| edit.add_app(index, AppList::Exclude));
                        })),
                )
                // Same capture, other list: naming the app in front
                // is how a keymap learns an exe name, whichever list
                // it is going on (owner decision 2026-07-26).
                .child(self.capture_button("exclude-capture", index, AppList::Exclude, cx)),
        )
    }

    /// One editable exe name per row with a per-row delete, in the table's
    /// shape so view and edit read alike.
    pub(super) fn string_table(
        &mut self,
        labels: &Labels,
        count: usize,
        field: impl Fn(usize) -> Field,
        remove: impl Fn(&mut EditState, usize) + Copy + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        let mut table = edit_table(
            &[(texts.config_column_app, Some(theme::EDIT_APP_COLUMN))],
            labels,
            cx,
        );
        for i in 0..count {
            let input = self.text_input(field(i), window, cx);
            table = table.child(
                edit_row(i, cx)
                    .child(edit_slot(Some(theme::EDIT_APP_COLUMN)).child(mono_box(
                        &input,
                        theme::EDIT_APP_BOX,
                        cx,
                    )))
                    .child(row_delete(("row-delete", i)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.reshape(cx, |edit, _| remove(edit, i));
                        },
                    ))),
            );
        }
        table
    }

    /// Editable remap rules: raw spellings on both sides (ADR 0049 decision 5
    /// — what the user wrote is what they edit), macros as comma-separated
    /// output. Each side carries its live reading or problem beneath it (B3),
    /// and the comment written next to the rule rides along read-only.
    pub(super) fn rules_table(
        &mut self,
        labels: &Labels,
        index: usize,
        keymap: &KeymapDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        let mut table = edit_table(
            &[
                (texts.config_rule_input, Some(theme::EDIT_RULE_COLUMN)),
                (texts.config_rule_output, None),
                (texts.config_rule_comment, Some(theme::EDIT_COMMENT_WIDTH)),
            ],
            labels,
            cx,
        );
        for (i, rule) in keymap.rules.iter().enumerate() {
            let input = self.notation_cell(
                labels,
                Field::RuleInput(index, i),
                Notation::Input,
                &rule.input,
                theme::EDIT_KEY_BOX,
                window,
                cx,
            );
            let output = self.notation_cell(
                labels,
                Field::RuleOutput(index, i),
                Notation::Output,
                &rule.output,
                0.0,
                window,
                cx,
            );
            // Comments belong to the file the draft came from, so they are
            // looked up by the keymap's origin, and keyed by the canonical
            // form: an input mid-typing simply finds none and the cell stays
            // empty until it parses.
            let comment =
                winremap::config::comments::canonical_input(&rule.input, &crate::layout::current())
                    .and_then(|canonical| {
                        keymap
                            .origin
                            .and_then(|origin| self.state.comments.keymap(origin))
                            .and_then(|comments| comments.rule(&canonical))
                            .map(str::to_owned)
                    })
                    .unwrap_or_default();
            table = table.child(
                edit_row(i, cx)
                    .child(edit_slot(Some(theme::EDIT_RULE_COLUMN)).child(input))
                    .child(edit_slot(None).child(output))
                    .child(
                        edit_slot(Some(theme::EDIT_COMMENT_WIDTH))
                            .children((!comment.is_empty()).then(|| labels.text(comment))),
                    )
                    .child(row_delete(("rule-delete", i)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.reshape(cx, |edit, _| edit.remove_rule(index, i));
                        },
                    ))),
            );
        }
        table
    }

    /// The "capture the foreground app" button (B4, screen design §6.3).
    /// Pressing it starts a countdown — the press itself puts the settings
    /// window in the foreground, which is exactly the wrong answer — and
    /// when it fires, the exe in front lands in the list (see
    /// [`Self::tick_capture`]).
    pub(super) fn capture_button(
        &mut self,
        id: &'static str,
        index: usize,
        target: AppList,
        cx: &mut Context<Self>,
    ) -> Button {
        let texts = i18n::t();
        let pending = self
            .state
            .edit
            .as_ref()
            .and_then(|edit| edit.capture.as_ref())
            .filter(|pending| pending.keymap == index && pending.target == target)
            .map(|pending| pending.deadline);
        match pending {
            Some(deadline) => {
                let left = deadline.saturating_duration_since(Instant::now());
                let seconds = left.as_secs_f32().ceil() as u64;
                Button::new(id)
                    .icon(icon(Icon::Hourglass))
                    .label(i18n::capture_countdown(seconds))
                    .disabled(true)
            }
            None => Button::new(id)
                .icon(icon(Icon::Apps))
                .label(texts.config_capture_app)
                .on_click(cx.listener(move |this, _, _, cx| {
                    crate::gui::log::action(i18n::t().config_capture_app);
                    if let Some(edit) = this.state.edit.as_mut() {
                        edit.start_capture(index, target, Instant::now());
                    }
                    cx.notify();
                })),
        }
    }
}
