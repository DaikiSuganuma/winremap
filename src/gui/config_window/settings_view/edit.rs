//! Edit mode on gpui (ADR 0049, v0.4 screen design §4.3 / §6 / §7): the
//! tree with its add/delete/reorder controls, the editable keymap and
//! general panes, the key-notation cells with their live readings, and the
//! footer band for validation and confirmations. The egui counterparts are
//! `edit.rs`, `edit_general.rs` and the second half of `nav.rs`.
//!
//! **The draft is the only copy of what is being edited.** A text box here
//! is a gpui-component input, which keeps its own text; every change is
//! written straight into the draft, and the boxes are thrown away and made
//! again from the draft whenever its shape changes — a row added, removed or
//! moved, another keymap selected. That way a box can never show row 3's text
//! in what has become row 2.

use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    App, Context, Div, Entity, FontWeight, SharedString, Subscription, Window, div, prelude::*, px,
    rgb,
};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState},
    popover::Popover,
    scroll::ScrollableElement as _,
    slider::{Slider, SliderEvent, SliderState},
};

use super::super::super::icons::Icon;
use super::super::edit::{Notation, NotationCheck, check_notation};
use super::super::nav::keymap_draft_label;
use super::super::{CAPTURE_DELAY, Capture, CaptureTarget, Notice, PendingAction, Selection};
use super::parts::{Labels, icon, own_note, section, weak};
use super::{SettingsWindow, panes};
use crate::i18n;
use crate::theme::{self, CELL_PAD, NOTE_GAP, gpui_windows as look};
use winremap::config::draft::{ConfigDraft, KeymapDraft, RuleDraft};
use winremap::ime_indicator_settings::{
    IndicatorSettings, MAX_INDICATOR_DURATION_MS, MAX_INDICATOR_SIZE, MIN_INDICATOR_DURATION_MS,
    MIN_INDICATOR_SIZE, parse_hex_color,
};
use winremap::keymap::{MAX_MACRO_DELAY_MS, SPECIAL_KEY_NAMES};

/// A text value of the draft that has a box on screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Field {
    Name(usize),
    App(usize, usize),
    Exclude(usize, usize),
    RuleInput(usize, usize),
    RuleOutput(usize, usize),
    RecordStart,
    RecordStop,
    RecordPlay,
    Triggers,
    CursorColor,
}

/// A numeric value of the draft that has a slider on screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Dial {
    Delay,
    Duration,
    Size,
    Opacity,
}

/// Where a field's text lives in the draft; `None` once its row is gone.
fn slot(draft: &mut ConfigDraft, field: Field) -> Option<&mut String> {
    match field {
        Field::Name(k) => draft.keymaps.get_mut(k).map(|keymap| &mut keymap.name),
        Field::App(k, i) => draft.keymaps.get_mut(k)?.application.get_mut(i),
        Field::Exclude(k, i) => draft.keymaps.get_mut(k)?.exclude.get_mut(i),
        Field::RuleInput(k, i) => draft
            .keymaps
            .get_mut(k)?
            .rules
            .get_mut(i)
            .map(|rule| &mut rule.input),
        Field::RuleOutput(k, i) => draft
            .keymaps
            .get_mut(k)?
            .rules
            .get_mut(i)
            .map(|rule| &mut rule.output),
        Field::RecordStart => Some(&mut draft.macro_record.start),
        Field::RecordStop => Some(&mut draft.macro_record.stop),
        Field::RecordPlay => Some(&mut draft.macro_record.play),
        Field::Triggers => Some(&mut draft.ime.trigger_keys),
        Field::CursorColor => Some(&mut draft.ime.cursor_color),
    }
}

fn dial_slot(draft: &mut ConfigDraft, dial: Dial) -> &mut String {
    match dial {
        Dial::Delay => &mut draft.macro_delay,
        Dial::Duration => &mut draft.ime.duration_ms,
        Dial::Size => &mut draft.ime.size,
        Dial::Opacity => &mut draft.ime.opacity,
    }
}

/// The boxes and sliders currently on screen, each with the subscription
/// that writes its changes into the draft. Dropping an entry ends both.
#[derive(Default)]
pub(super) struct Inputs {
    texts: HashMap<Field, (Entity<InputState>, Subscription)>,
    dials: HashMap<Dial, (Entity<SliderState>, Subscription)>,
}

impl Inputs {
    /// Forgets every box, so the next drawing makes them again from the
    /// draft. Called whenever the draft changed by anything but typing.
    pub(super) fn clear(&mut self) {
        self.texts.clear();
        self.dials.clear();
    }
}

impl SettingsWindow {
    /// Performs what a header or footer button asked for (see
    /// [`PendingAction`]). On egui these waited for the next frame; gpui
    /// builds a drawing from the state as it is afterwards, so they run at
    /// once.
    pub(super) fn act(&mut self, action: PendingAction, cx: &mut Context<Self>) {
        let path = crate::gui::active_config_path();
        self.state.apply(action, &path);
        self.inputs.clear();
        cx.notify();
    }

    /// Changes the draft's shape — or which part of it is shown — and has
    /// the boxes made again to match.
    fn reshape(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut ConfigDraft, &mut Selection),
    ) {
        if let Some(edit) = self.state.edit.as_mut() {
            change(&mut edit.draft, &mut self.state.selection);
        }
        self.inputs.clear();
        cx.notify();
    }

    /// The box for `field`, made from the draft's text the first time it is
    /// asked for.
    fn text_input(
        &mut self,
        field: Field,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some((input, _)) = self.inputs.texts.get(&field) {
            return input.clone();
        }
        let value = self
            .state
            .edit
            .as_mut()
            .and_then(|edit| slot(&mut edit.draft, field).cloned())
            .unwrap_or_default();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
        let subscription = cx.subscribe(&input, move |this, input, event: &InputEvent, cx| {
            if !matches!(event, InputEvent::Change) {
                return;
            }
            let value = input.read(cx).value().to_string();
            if let Some(edit) = this.state.edit.as_mut()
                && let Some(slot) = slot(&mut edit.draft, field)
                && *slot != value
            {
                *slot = value;
                // The reading under a notation box, and the label of the
                // keymap in the tree, follow the text.
                cx.notify();
            }
        });
        self.inputs
            .texts
            .insert(field, (input.clone(), subscription));
        input
    }

    /// The slider for `dial`. Always in range by construction, which is why
    /// the numeric settings are sliders and not boxes (screen design §4.4).
    fn slider(
        &mut self,
        dial: Dial,
        range: (u32, u32),
        fallback: u32,
        cx: &mut Context<Self>,
    ) -> (Entity<SliderState>, u32) {
        let current = self
            .state
            .edit
            .as_mut()
            .and_then(|edit| dial_slot(&mut edit.draft, dial).trim().parse::<u32>().ok())
            .unwrap_or(fallback);
        if let Some((slider, _)) = self.inputs.dials.get(&dial) {
            return (slider.clone(), current);
        }
        let slider = cx.new(|_| {
            SliderState::new()
                .min(range.0 as f32)
                .max(range.1 as f32)
                .step(1.0)
                .default_value(current as f32)
        });
        let subscription = cx.subscribe(&slider, move |this, _, event: &SliderEvent, cx| {
            // Both a drag in progress and its release carry the value.
            let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
            let number = (value.end().round().max(0.0) as u32).to_string();
            if let Some(edit) = this.state.edit.as_mut() {
                *dial_slot(&mut edit.draft, dial) = number;
                cx.notify();
            }
        });
        self.inputs
            .dials
            .insert(dial, (slider.clone(), subscription));
        (slider, current)
    }

    /// Fires a foreground capture whose countdown has run out, and keeps the
    /// count ticking while one is running. Called from the window's poll.
    pub(super) fn tick_capture(&mut self, cx: &mut Context<Self>) {
        let Some(edit) = self.state.edit.as_mut() else {
            return;
        };
        let Some(pending) = edit.capture.as_ref() else {
            return;
        };
        if pending.deadline <= Instant::now() {
            // Asked directly rather than read from the hook's cache: that
            // cache is a thread_local belonging to the message loop, and
            // this is the GUI thread (ADR 0065). The call is the safe public
            // surface of `window` — no unsafe enters the GUI (invariant 3).
            let exe = crate::window::query_foreground_exe();
            let list =
                edit.draft
                    .keymaps
                    .get_mut(pending.keymap)
                    .map(|keymap| match pending.target {
                        CaptureTarget::Apps => &mut keymap.application,
                        CaptureTarget::Exclude => &mut keymap.exclude,
                    });
            if let Some(list) = list
                && !exe.is_empty()
                && !list.iter().any(|app| app.eq_ignore_ascii_case(&exe))
            {
                list.push(exe);
            }
            edit.capture = None;
            self.inputs.clear();
        }
        cx.notify();
    }

    /// The window body in edit mode: everything shows the draft, never the
    /// live table (ADR 0049) — a tray reload changes what the hook does, not
    /// what is being edited.
    pub(super) fn edit_body(
        &mut self,
        labels: &Labels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let pad = px(f32::from(theme::PANEL_PAD));
        let border = cx.theme().border;
        let Some(draft) = self.state.edit.as_ref().map(|edit| edit.draft.clone()) else {
            return div();
        };
        let selection = self.state.selection;
        let shown = match selection {
            Selection::Keymap(index) if index < draft.keymaps.len() => Some(index),
            _ => None,
        };

        let tree = div()
            .w(px(look::NAV_WIDTH))
            .flex_none()
            .h_full()
            .border_r_1()
            .border_color(border)
            .child(
                div()
                    .size_full()
                    .px(pad)
                    .overflow_y_scrollbar()
                    .child(self.edit_nav(labels, &draft, shown, cx)),
            );

        let detail = match shown {
            Some(index) => self.keymap_edit_pane(labels, index, &draft.keymaps[index], window, cx),
            None => self.general_edit_pane(labels, &draft, window, cx),
        };
        let centre = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .px(pad)
            .child(breadcrumb_edit(labels, &draft, shown, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(div().size_full().overflow_y_scrollbar().child(detail)),
            );

        let legend = shown.map(|_| {
            div()
                .w(px(look::LEGEND_WIDTH))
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
            .min_h_0()
            .child(tree)
            .child(centre)
            .children(legend)
    }

    /// The navigation tree in edit mode: the same rows over the draft, plus
    /// the keymap add/delete/reorder controls (screen design §3.1).
    fn edit_nav(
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
                            this.reshape(cx, |draft, selection| {
                                draft.keymaps.push(KeymapDraft::default());
                                *selection = Selection::Keymap(draft.keymaps.len() - 1);
                            });
                        }),
                    ),
                )
                .child(
                    tool_button("keymap-remove", Icon::Dash, texts.config_keymap_remove)
                        .disabled(selected.is_none())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |draft, selection| {
                                if index >= draft.keymaps.len() {
                                    return;
                                }
                                draft.keymaps.remove(index);
                                *selection = if draft.keymaps.is_empty() {
                                    Selection::General
                                } else {
                                    Selection::Keymap(index.min(draft.keymaps.len() - 1))
                                };
                            });
                        })),
                )
                .child(
                    tool_button("keymap-up", Icon::ArrowUp, texts.config_move_up)
                        .disabled(!selected.is_some_and(|index| index > 0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |draft, selection| {
                                if index > 0 && index < draft.keymaps.len() {
                                    draft.keymaps.swap(index - 1, index);
                                    *selection = Selection::Keymap(index - 1);
                                }
                            });
                        })),
                )
                .child(
                    tool_button("keymap-down", Icon::ArrowDown, texts.config_move_down)
                        .disabled(!selected.is_some_and(|index| index + 1 < count))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let Some(index) = selected else { return };
                            this.reshape(cx, |draft, selection| {
                                if index + 1 < draft.keymaps.len() {
                                    draft.keymaps.swap(index, index + 1);
                                    *selection = Selection::Keymap(index + 1);
                                }
                            });
                        })),
                ),
        )
    }

    /// The keymap detail pane, editable (screen design §4.3). The section
    /// order and headings are the viewer's; only the cells become inputs.
    fn keymap_edit_pane(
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
            .pt(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_wrap()
                    .child(labels.text(texts.config_field_name))
                    .child(key_label(labels, "name", cx))
                    .child(mono_box(&name, 240.0, cx)),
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
                move |draft, i| {
                    if let Some(keymap) = draft.keymaps.get_mut(index)
                        && i < keymap.application.len()
                    {
                        keymap.application.remove(i);
                    }
                },
                window,
                cx,
            ));
        // With "*" on the list every application already matches, so adding
        // one, capturing one, or asking for "*" again all say nothing — the
        // buttons go rather than sit there inert (owner decision 2026-07-26).
        // Removing the "*" row brings them back.
        if !all_apps {
            pane = pane.child(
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
                                this.reshape(cx, |draft, _| {
                                    if let Some(keymap) = draft.keymaps.get_mut(index) {
                                        keymap.application.push(String::new());
                                    }
                                });
                            })),
                    )
                    .child(self.capture_button("app-capture", index, CaptureTarget::Apps, cx))
                    .child(
                        Button::new("app-all")
                            .icon(icon(Icon::Apps))
                            .label(texts.config_target_all_apps)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.reshape(cx, |draft, _| {
                                    // Replaces rather than appends: "*" beside
                                    // exe names is a validation error, not a
                                    // wider list (config-spec §3).
                                    if let Some(keymap) = draft.keymaps.get_mut(index) {
                                        keymap.application = vec!["*".to_owned()];
                                    }
                                });
                            })),
                    ),
            );
        }
        pane = pane.child(own_note(labels, texts.config_apps_case_note));

        // Exclusions only mean anything against "*".
        if all_apps {
            pane = pane
                .child(section(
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
                    move |draft, i| {
                        if let Some(keymap) = draft.keymaps.get_mut(index)
                            && i < keymap.exclude.len()
                        {
                            keymap.exclude.remove(i);
                        }
                    },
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
                                    this.reshape(cx, |draft, _| {
                                        if let Some(keymap) = draft.keymaps.get_mut(index) {
                                            keymap.exclude.push(String::new());
                                        }
                                    });
                                })),
                        )
                        // Same capture, other list: naming the app in front
                        // is how a keymap learns an exe name, whichever list
                        // it is going on (owner decision 2026-07-26).
                        .child(self.capture_button(
                            "exclude-capture",
                            index,
                            CaptureTarget::Exclude,
                            cx,
                        )),
                );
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
                            this.reshape(cx, |draft, _| {
                                if let Some(keymap) = draft.keymaps.get_mut(index) {
                                    keymap.rules.push(RuleDraft::default());
                                }
                            });
                        })),
                )
                .child(key_names_help("key-names-rules")),
        )
        .child(div().h(px(theme::SECTION_GAP)))
    }

    /// One editable exe name per row with a per-row delete, in the table's
    /// shape so view and edit read alike.
    fn string_table(
        &mut self,
        labels: &Labels,
        count: usize,
        field: impl Fn(usize) -> Field,
        remove: impl Fn(&mut ConfigDraft, usize) + Copy + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        let mut table = edit_table(&[(texts.config_column_app, Some(280.0))], labels, cx);
        for i in 0..count {
            let input = self.text_input(field(i), window, cx);
            table = table.child(
                edit_row(i, cx)
                    .child(edit_slot(Some(280.0)).child(mono_box(&input, 260.0, cx)))
                    .child(row_delete(("row-delete", i)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.reshape(cx, |draft, _| remove(draft, i));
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
    fn rules_table(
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
                (texts.config_rule_input, Some(180.0)),
                (texts.config_rule_output, None),
                (texts.config_rule_comment, Some(look::EDIT_COMMENT_WIDTH)),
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
                160.0,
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
                    .child(edit_slot(Some(180.0)).child(input))
                    .child(edit_slot(None).child(output))
                    .child(
                        edit_slot(Some(look::EDIT_COMMENT_WIDTH))
                            .children((!comment.is_empty()).then(|| labels.text(comment))),
                    )
                    .child(row_delete(("rule-delete", i)).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.reshape(cx, |draft, _| {
                                if let Some(keymap) = draft.keymaps.get_mut(index)
                                    && i < keymap.rules.len()
                                {
                                    keymap.rules.remove(i);
                                }
                            });
                        },
                    ))),
            );
        }
        table
    }

    /// A key-notation edit cell: the box — warn-bordered when invalid — with
    /// its reading (ⓘ) or the problem (⚠) directly beneath (screen design
    /// §6).
    #[allow(clippy::too_many_arguments)] // One cell, seven facts about it; a struct would only rename them.
    fn notation_cell(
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
                    .text_size(px(look::FEEDBACK_TEXT))
                    .text_color(theme.muted_foreground)
                    .child(labels.text(format!("\u{24d8} {reading}"))),
            ),
            Some(NotationCheck::Invalid(reason)) => Some(
                div()
                    .text_size(px(look::FEEDBACK_TEXT))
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

    /// The "capture the foreground app" button (B4, screen design §6.3).
    /// Pressing it starts a countdown — the press itself puts the settings
    /// window in the foreground, which is exactly the wrong answer — and
    /// when it fires, the exe in front lands in the list (see
    /// [`Self::tick_capture`]).
    fn capture_button(
        &mut self,
        id: &'static str,
        index: usize,
        target: CaptureTarget,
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
                        edit.capture = Some(Capture {
                            keymap: index,
                            target,
                            deadline: Instant::now() + CAPTURE_DELAY,
                        });
                    }
                    cx.notify();
                })),
        }
    }

    /// General settings, editable (screen design §4.4): sliders for the
    /// numeric ranges, checkboxes for the flags, and key notation as text.
    /// The recorded macro stays the live, read-only box.
    fn general_edit_pane(
        &mut self,
        labels: &Labels,
        draft: &ConfigDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
        let defaults = IndicatorSettings::default();
        // Show whichever spelling the file uses (ADR 0039); saving keeps it.
        let delay_key = if draft.uses_legacy_delay_key {
            "macro_delay_ms"
        } else {
            "delay_ms"
        };
        let mut pane = div()
            .flex()
            .flex_col()
            .gap(px(f32::from(CELL_PAD) * 2.0))
            .pt(px(8.0))
            .child(section(
                labels,
                Icon::Macro,
                texts.config_macro_section,
                "[macro]",
                cx,
            ))
            .child(self.slider_row(
                labels,
                texts.config_macro_delay,
                delay_key,
                Dial::Delay,
                (0, MAX_MACRO_DELAY_MS),
                0,
                cx,
            ));
        for (label, key, field, text) in [
            (
                texts.config_macro_record_start,
                "record_start",
                Field::RecordStart,
                &draft.macro_record.start,
            ),
            (
                texts.config_macro_record_stop,
                "record_stop",
                Field::RecordStop,
                &draft.macro_record.stop,
            ),
            (
                texts.config_macro_record_play,
                "record_play",
                Field::RecordPlay,
                &draft.macro_record.play,
            ),
        ] {
            let cell = self.notation_cell(labels, field, Notation::Chord, text, 160.0, window, cx);
            pane = pane.child(setting_row(labels, label, key, cx).child(cell));
        }
        pane = pane.child(div().flex().child(key_names_help("key-names-record")));

        // Live runtime state, not a file value — deliberately outside the
        // editable rows, exactly as in view mode.
        if crate::macro_record::recorded().is_some() {
            pane = pane.child(panes::recorded_macro(labels, cx));
        }

        pane = pane.child(section(
            labels,
            Icon::Ime,
            texts.config_ime_indicator,
            "[ime_indicator]",
            cx,
        ));
        let enabled = draft.ime.enabled.unwrap_or(defaults.enabled);
        pane = pane.child(
            div().flex().child(
                Checkbox::new("ime-enabled")
                    .label(texts.config_ime_enabled)
                    .checked(enabled)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.reshape(cx, |draft, _| draft.ime.enabled = Some(on));
                    })),
            ),
        );
        if enabled {
            for (label, key, dial, range, fallback) in [
                (
                    texts.config_ime_duration,
                    "duration_ms",
                    Dial::Duration,
                    (MIN_INDICATOR_DURATION_MS, MAX_INDICATOR_DURATION_MS),
                    defaults.duration_ms,
                ),
                (
                    texts.config_ime_size,
                    "size",
                    Dial::Size,
                    (MIN_INDICATOR_SIZE, MAX_INDICATOR_SIZE),
                    defaults.size,
                ),
                (
                    texts.config_ime_opacity,
                    "opacity",
                    Dial::Opacity,
                    (0, 255),
                    u32::from(defaults.opacity),
                ),
            ] {
                pane = pane.child(self.slider_row(labels, label, key, dial, range, fallback, cx));
            }
            let show_app = draft.ime.show_app_name.unwrap_or(defaults.show_app_name);
            let triggers = self.notation_cell(
                labels,
                Field::Triggers,
                Notation::ChordList,
                &draft.ime.trigger_keys,
                220.0,
                window,
                cx,
            );
            pane = pane
                .child(
                    div().flex().child(
                        Checkbox::new("ime-show-app")
                            .label(texts.config_ime_show_app_name)
                            .checked(show_app)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                let on = *on;
                                this.reshape(cx, |draft, _| draft.ime.show_app_name = Some(on));
                            })),
                    ),
                )
                .child(
                    setting_row(labels, texts.config_ime_triggers, "trigger_keys", cx)
                        .child(triggers)
                        .child(key_names_help("key-names-triggers")),
                );
        }

        // Outside the `enabled` block on purpose. The tint is independent of
        // the panel (ADR 0067) — it works with `enabled = false`, and
        // acceptance M-6 is the item that checks exactly that. Nesting it
        // would tell the reader the panel has to be switched on first, which
        // is not true.
        let tint = draft
            .ime
            .change_cursor_color
            .unwrap_or(defaults.change_cursor_color);
        pane = pane.child(
            div().flex().child(
                Checkbox::new("ime-tint")
                    .label(texts.config_ime_change_cursor_color)
                    .checked(tint)
                    .on_click(cx.listener(|this, on: &bool, _, cx| {
                        let on = *on;
                        this.reshape(cx, |draft, _| draft.ime.change_cursor_color = Some(on));
                    })),
            ),
        );
        if tint {
            let cell = self.color_cell(
                labels,
                &draft.ime.cursor_color,
                defaults.cursor_color,
                window,
                cx,
            );
            pane = pane.child(
                setting_row(labels, texts.config_ime_cursor_color, "cursor_color", cx).child(cell),
            );
        }
        pane.child(div().h(px(theme::SECTION_GAP)))
    }

    /// "label  key  [slider]  value" for one numeric setting.
    #[allow(clippy::too_many_arguments)] // One row, seven facts about it; a struct would only rename them.
    fn slider_row(
        &mut self,
        labels: &Labels,
        label: &str,
        key: &str,
        dial: Dial,
        range: (u32, u32),
        fallback: u32,
        cx: &mut Context<Self>,
    ) -> Div {
        let (slider, current) = self.slider(dial, range, fallback, cx);
        setting_row(labels, label, key, cx)
            .child(
                div()
                    .w(px(look::SLIDER_WIDTH))
                    .mx_2()
                    .flex_none()
                    .child(Slider::new(&slider).accessibility_label(label.to_owned())),
            )
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(cx.theme().mono_font_size)
                    .child(labels.text(current.to_string())),
            )
    }

    /// A `#rrggbb` edit cell: the box — warn-bordered when it does not parse
    /// — followed by a swatch of the colour it resolves to. `#rrggbb` is the
    /// only spelling the config takes, so a typo is worth showing rather than
    /// silently becoming the default at load time. An empty box is not a
    /// typo: it means the key is absent, which is the default colour.
    fn color_cell(
        &mut self,
        labels: &Labels,
        text: &str,
        fallback: (u8, u8, u8),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let input = self.text_input(Field::CursorColor, window, cx);
        let theme = cx.theme();
        let trimmed = text.trim();
        let parsed = if trimmed.is_empty() {
            Some(fallback)
        } else {
            parse_hex_color(trimmed)
        };
        let cell =
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(boxed(&input, 100.0, parsed.is_none(), cx));
        match parsed {
            Some((r, g, b)) => cell.child(
                div()
                    .size(px(18.0))
                    .flex_none()
                    .rounded(px(2.0))
                    .border_1()
                    .border_color(theme.border)
                    .bg(rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))),
            ),
            None => cell.child(
                div()
                    .text_size(px(look::FEEDBACK_TEXT))
                    .text_color(theme.warning)
                    .child(labels.text(format!(
                        "\u{26a0} {}",
                        i18n::t().config_ime_cursor_color_hint
                    ))),
            ),
        }
    }

    /// The edit-mode footer band: validation results and confirmations
    /// (screen design §6.4/§7). Absent when there is nothing to say.
    pub(super) fn footer(&mut self, labels: &Labels, cx: &mut Context<Self>) -> Option<Div> {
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

/// The edit-mode breadcrumb: the same crumbs over the draft, with the
/// editing banner at the right end (screen design §4.1) — the header colour
/// says it, this spells it out.
fn breadcrumb_edit(labels: &Labels, draft: &ConfigDraft, shown: Option<usize>, cx: &App) -> Div {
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

/// The TOML key beside a friendly label, so the window doubles as a map back
/// to the file.
fn key_label(labels: &Labels, key: &str, cx: &App) -> Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(cx.theme().mono_font_size)
        .text_color(cx.theme().muted_foreground)
        .child(labels.text(key.to_owned()))
}

/// "label  key" at the head of one setting's row; the control follows.
fn setting_row(labels: &Labels, label: &str, key: &str, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_2()
        .child(labels.text(label.to_owned()))
        .child(key_label(labels, key, cx))
}

/// A text box of a set width, in the monospace face: everything typed into
/// this window is something that goes into the file.
fn mono_box(input: &Entity<InputState>, width: f32, cx: &App) -> Div {
    boxed(input, width, false, cx)
}

/// The same, with the warning border a value that does not parse gets.
fn boxed(input: &Entity<InputState>, width: f32, invalid: bool, cx: &App) -> Div {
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
fn tool_button(id: &'static str, mark: Icon, hint: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon(mark))
        .tooltip(hint)
}

/// The per-row delete at the end of an editable row.
fn row_delete(id: impl Into<gpui::ElementId>) -> Button {
    Button::new(id).ghost().small().icon(icon(Icon::Close))
}

/// The frame and header band of an editable table, in the read-only table's
/// look. A column with a width is that wide; one without takes the rest.
fn edit_table(columns: &[(&str, Option<f32>)], labels: &Labels, cx: &App) -> Div {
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

fn edit_row(index: usize, cx: &App) -> Div {
    div()
        .flex()
        .items_start()
        .when(index.is_multiple_of(2), |row| {
            row.bg(look::table_stripe(cx.theme()))
        })
}

fn edit_slot(width: Option<f32>) -> Div {
    let slot = div()
        .px(px(f32::from(CELL_PAD) * 2.0))
        .py(px(f32::from(CELL_PAD)));
    match width {
        Some(width) => slot.flex_none().w(px(width)),
        None => slot.flex_1().min_w_0(),
    }
}

/// The key-name reference behind a `?` button (screen design §6.5),
/// generated from the parser's own list so the two cannot drift.
fn key_names_help(id: &'static str) -> impl IntoElement {
    let texts = i18n::t();
    Popover::new(id)
        .trigger(
            Button::new((id, 0usize))
                .ghost()
                .small()
                .icon(icon(Icon::Notation))
                .tooltip(texts.config_keys_title),
        )
        .content(|_, _, cx| {
            let texts = i18n::t();
            let theme = cx.theme();
            let labels = Labels::default();
            // Read off the keyboard rather than listed: `;` and `:` are on
            // different keys depending on the layout, so a fixed list would
            // be wrong for half the readers (ADR 0063).
            let symbols = crate::layout::current().symbol_keys();
            let symbols = if symbols.is_empty() {
                texts.config_keys_symbols_unknown.to_owned()
            } else {
                symbols
                    .iter()
                    .map(|(face, _)| face.to_string())
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let rows: [(&str, SharedString); 5] = [
                (texts.config_keys_mods, "C-  A-  S-  W-".into()),
                (texts.config_keys_chars, texts.config_keys_chars_list.into()),
                (
                    texts.config_keys_function,
                    texts.config_keys_function_list.into(),
                ),
                (
                    texts.config_keys_special,
                    SPECIAL_KEY_NAMES.join(" ").into(),
                ),
                (texts.config_keys_symbols, symbols.into()),
            ];
            let mut list = div()
                .flex()
                .flex_col()
                .gap(px(f32::from(CELL_PAD) * 2.0))
                .w(px(look::KEY_HELP_WIDTH))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(labels.text(texts.config_keys_title)),
                );
            for (what, keys) in rows {
                list = list.child(
                    div()
                        .flex()
                        .gap_3()
                        .child(div().w(px(96.0)).flex_none().child(labels.text(what)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_family(theme.mono_font_family.clone())
                                .text_size(theme.mono_font_size)
                                .child(labels.text(keys)),
                        ),
                );
            }
            list.child(
                div()
                    .text_size(px(look::FEEDBACK_TEXT))
                    .child(labels.text(texts.config_keys_symbols_note)),
            )
        })
}
