//! The editable general settings: `[macro]` and `[ime_indicator]`.

use gpui::{Context, Div, Window, div, prelude::*, px, rgb};
use gpui_component::{ActiveTheme as _, checkbox::Checkbox, slider::Slider};

use super::cells::{boxed, setting_row};
use super::help::key_names_help;
use crate::gui::config_window::fields::{Dial, Field};
use crate::gui::config_window::notation::Notation;
use crate::gui::gpui::settings::parts::{Labels, section};
use crate::gui::gpui::settings::{SettingsWindow, panes};
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD};
use winremap::config::draft::ConfigDraft;
use winremap::ime_indicator_settings::{
    IndicatorSettings, MAX_INDICATOR_DURATION_MS, MAX_INDICATOR_SIZE, MIN_INDICATOR_DURATION_MS,
    MIN_INDICATOR_SIZE, parse_hex_color,
};
use winremap::keymap::MAX_MACRO_DELAY_MS;

impl SettingsWindow {
    /// General settings, editable (screen design §4.4): sliders for the
    /// numeric ranges, checkboxes for the flags, and key notation as text.
    /// The recorded macro stays the live, read-only box.
    pub(super) fn general_edit_pane(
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
            .pt(px(theme::PANE_TOP_GAP))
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
        pane = pane.children(self.record_rows(labels, draft, window, cx));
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
                        this.reshape(cx, |edit, _| edit.draft.ime.enabled = Some(on));
                    })),
            ),
        );
        if enabled {
            pane = self.panel_rows(pane, labels, draft, &defaults, window, cx);
        }

        // Outside the `enabled` block on purpose. The tint is independent of
        // the panel (ADR 0067) — it works with `enabled = false`, and
        // acceptance M-6 is the item that checks exactly that. Nesting it
        // would tell the reader the panel has to be switched on first, which
        // is not true.
        pane = self.tint_rows(pane, labels, draft, &defaults, window, cx);
        pane.child(div().h(px(theme::SECTION_GAP)))
    }

    /// The three recording keys, each a box with its reading.
    fn record_rows(
        &mut self,
        labels: &Labels,
        draft: &ConfigDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let texts = i18n::t();
        let mut rows = Vec::new();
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
            let cell = self.notation_cell(
                labels,
                field,
                Notation::Chord,
                text,
                theme::EDIT_KEY_BOX,
                window,
                cx,
            );
            rows.push(setting_row(labels, label, key, cx).child(cell));
        }
        rows
    }

    /// The settings that only mean anything while the panel is switched on.
    fn panel_rows(
        &mut self,
        mut pane: Div,
        labels: &Labels,
        draft: &ConfigDraft,
        defaults: &IndicatorSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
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
            theme::EDIT_TRIGGERS_BOX,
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
                            this.reshape(cx, |edit, _| edit.draft.ime.show_app_name = Some(on));
                        })),
                ),
            )
            .child(
                setting_row(labels, texts.config_ime_triggers, "trigger_keys", cx)
                    .child(triggers)
                    .child(key_names_help("key-names-triggers")),
            );
        pane
    }

    /// Whether the mouse cursor is tinted, and in what colour.
    fn tint_rows(
        &mut self,
        mut pane: Div,
        labels: &Labels,
        draft: &ConfigDraft,
        defaults: &IndicatorSettings,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let texts = i18n::t();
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
                        this.reshape(cx, |edit, _| edit.draft.ime.change_cursor_color = Some(on));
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
        pane
    }

    /// "label  key  [slider]  value" for one numeric setting.
    #[allow(clippy::too_many_arguments)] // One row, seven facts about it; a struct would only rename them.
    pub(super) fn slider_row(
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
                    .w(px(theme::SLIDER_WIDTH))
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
    pub(super) fn color_cell(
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
        let cell = div().flex().items_center().gap_2().child(boxed(
            &input,
            theme::EDIT_COLOR_BOX,
            parsed.is_none(),
            cx,
        ));
        match parsed {
            Some((r, g, b)) => cell.child(
                div()
                    .size(px(theme::SWATCH_SIZE))
                    .flex_none()
                    .rounded(px(theme::MARK_ROUNDING))
                    .border_1()
                    .border_color(theme.border)
                    .bg(rgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))),
            ),
            None => cell.child(
                div()
                    .text_size(px(theme::FEEDBACK_TEXT))
                    .text_color(theme.warning)
                    .child(labels.text(format!(
                        "\u{26a0} {}",
                        i18n::t().config_ime_cursor_color_hint
                    ))),
            ),
        }
    }
}
