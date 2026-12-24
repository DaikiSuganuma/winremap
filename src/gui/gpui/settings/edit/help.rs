//! The key-name reference behind a `?` button.

use gpui::{FontWeight, SharedString, div, prelude::*, px};
use gpui_component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    popover::Popover,
};

use crate::gui::gpui::settings::parts::{Labels, icon};
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD};
use winremap::keymap::SPECIAL_KEY_NAMES;

/// The key-name reference behind a `?` button (screen design §6.5),
/// generated from the parser's own list so the two cannot drift.
pub(super) fn key_names_help(id: &'static str) -> impl IntoElement {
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
                .w(px(theme::KEY_HELP_WIDTH))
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
                        .child(
                            div()
                                .w(px(theme::KEY_HELP_LABEL_WIDTH))
                                .flex_none()
                                .child(labels.text(what)),
                        )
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
                    .text_size(px(theme::FEEDBACK_TEXT))
                    .child(labels.text(texts.config_keys_symbols_note)),
            )
        })
}
