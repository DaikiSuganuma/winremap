//! What the settings window shows while it is not being edited, on gpui: the
//! navigation tree, the breadcrumb, a keymap's targets and rules, the general
//! settings, and the notation legend. The egui counterparts are `nav.rs`,
//! `view.rs` and `help.rs`; what the rows *say* is computed by the functions
//! those files share with this one.

use gpui::{
    App, Context, Div, FontWeight, Role, SharedString, Stateful, Window, div, prelude::*, px,
};
use gpui_component::{
    ActiveTheme as _,
    button::{Button, ButtonVariants as _},
};

use super::super::super::icons::Icon;
use super::super::Selection;
use super::super::nav::keymap_label;
use super::super::view::{
    SettingRow, ime_rows, macro_note_text, macro_rows, recorded_macro_text, rule_rows,
    shared_inputs,
};
use super::SettingsWindow;
use super::parts::{Labels, Tone, cell, icon, note, own_note, section, table, weak};
use crate::i18n;
use crate::theme::{self, CELL_PAD, NOTE_GAP, SECTION_TEXT};
use winremap::config::comments::{ConfigComments, KeymapComments};
use winremap::keymap::{AppFilter, Keymap, RemapTable};

/// The navigation tree (v0.4 screen design §3): icons, an indent for the
/// keymaps under their heading, no expand/collapse.
pub(super) fn nav_list(
    selection: Selection,
    labels: &Labels,
    table: &RemapTable,
    cx: &mut Context<SettingsWindow>,
) -> Div {
    let texts = i18n::t();
    let mut list = div()
        .flex()
        .flex_col()
        .pt(px(4.0))
        .child(nav_row(
            "nav-general",
            selection == Selection::General,
            false,
            Icon::Gear,
            texts.config_general.into(),
            Selection::General,
            cx,
        ))
        // The group heading draws the tree's hierarchy; it is not a
        // destination itself.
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
    if table.keymaps.is_empty() {
        list = list.child(weak(labels, texts.config_no_keymaps, cx));
    }
    for (index, keymap) in table.keymaps.iter().enumerate() {
        list = list.child(nav_row(
            ("nav-keymap", index),
            selection == Selection::Keymap(index),
            true,
            Icon::Apps,
            keymap_label(keymap).into(),
            Selection::Keymap(index),
            cx,
        ));
    }
    list
}

/// One row of the navigation tree: an icon, a label, and — when selected — a
/// full-width grey fill like Explorer's (owner decision 2026-07-22).
///
/// The row is the control, so the row carries the name: assistive technology
/// and the UI tests see one tree item called by its label, which they can
/// press, rather than a label inside something unnamed.
pub(super) fn nav_row(
    id: impl Into<gpui::ElementId>,
    selected: bool,
    indented: bool,
    mark: Icon,
    label: SharedString,
    target: Selection,
    cx: &mut Context<SettingsWindow>,
) -> Stateful<Div> {
    let theme = cx.theme();
    let selection_fill = theme::gpui_windows::sidebar_selection_fill(theme);
    let hover_fill = theme::gpui_windows::sidebar_hover_fill(theme);
    div()
        .id(id)
        .role(Role::TreeItem)
        .aria_label(label.clone())
        .aria_selected(selected)
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .h(px(theme::NAV_ROW_HEIGHT))
        .px(px(6.0))
        .rounded(px(2.0))
        .cursor_pointer()
        .when(indented, |row| row.pl(px(6.0 + theme::NAV_INDENT)))
        .when(selected, |row| row.bg(selection_fill))
        .when(!selected, |row| row.hover(|row| row.bg(hover_fill)))
        .child(icon(mark))
        .child(div().truncate().child(label))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.selection = target;
            cx.notify();
        }))
}

/// The breadcrumb over the detail pane: where you are, Explorer-style (v0.4
/// screen design §4.1). Display only — the tree does the moving.
pub(super) fn breadcrumb(
    labels: &Labels,
    table: &RemapTable,
    selection: Selection,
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
    match selection {
        Selection::Keymap(index) if table.keymaps.get(index).is_some() => crumbs
            .child(weak(labels, texts.config_keymaps, cx))
            .child(weak(labels, ">", cx))
            .child(labels.text(keymap_label(&table.keymaps[index]))),
        // Mirrors the detail pane's reload fallback.
        _ => crumbs.child(labels.text(texts.config_general)),
    }
}

/// A keymap's targets and rules, as the live table has them.
pub(super) fn keymap_pane(
    labels: &Labels,
    table_data: &RemapTable,
    index: usize,
    keymap: &Keymap,
    comments: Option<&KeymapComments>,
    window: &Window,
    cx: &App,
) -> Div {
    let texts = i18n::t();
    let theme = cx.theme();
    let mut pane = div().flex().flex_col().pt(px(8.0));
    // No pane title: the breadcrumb and the tree already name the keymap,
    // and a third repetition said nothing new (owner feedback 2026-07-22).
    // The name row and its same-line comment carry what the file says.
    if !keymap.name.is_empty() {
        // One "label  key = value" row. The TOML key is shown next to the
        // friendly label so the window doubles as a map back to the file.
        pane = pane
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(labels.text(texts.config_field_name))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .font_family(theme.mono_font_family.clone())
                            .text_size(theme.mono_font_size)
                            .child(weak(labels, "name", cx))
                            .child(weak(labels, "=", cx))
                            .child(labels.text(keymap.name.clone())),
                    ),
            )
            .children(note(labels, comments.and_then(|c| c.field("name")), cx));
    }

    pane = pane
        .child(section(
            labels,
            Icon::Apps,
            texts.config_field_apps,
            "application",
            cx,
        ))
        .children(note(
            labels,
            comments.and_then(|c| c.field("application")),
            cx,
        ));
    pane = match &keymap.apps {
        // One row, so the targets are always in the same place whichever
        // form the keymap uses. The file may well have a comment on the
        // `"*"` line; ours is only the fallback for a config that says
        // nothing.
        AppFilter::All { .. } => pane.child(app_table(
            labels,
            &[texts.config_apps_all.to_owned()],
            &|_| {
                comments
                    .and_then(|c| c.app("*"))
                    .or(Some(texts.config_apps_all_note))
            },
            window,
            cx,
        )),
        AppFilter::Names(names) => pane.child(app_table(
            labels,
            names,
            &|name| comments.and_then(|c| c.app(name)),
            window,
            cx,
        )),
    };

    if let AppFilter::All { exclude } = &keymap.apps {
        pane = pane
            .child(section(
                labels,
                Icon::Exclude,
                texts.config_field_exclude,
                "exclude",
                cx,
            ))
            .children(note(labels, comments.and_then(|c| c.field("exclude")), cx))
            .child(app_table(
                labels,
                exclude,
                &|name| comments.and_then(|c| c.exclude(name)),
                window,
                cx,
            ));
    }

    pane.child(section(
        labels,
        Icon::Rules,
        texts.config_rules,
        "[keymap.remap]",
        cx,
    ))
    .child(rules(
        labels, table_data, index, keymap, comments, window, cx,
    ))
    .children(macro_note_text(keymap).map(|text| own_note(labels, &text)))
    // Room under the last line, so it does not sit on the status bar.
    .child(div().h(px(theme::SECTION_GAP)))
}

/// Exe names one per row, each with whatever the user wrote next to it in
/// the file: a comma-joined run of eight is unreadable, which is exactly what
/// a global keymap's exclude list looks like.
fn app_table<'a>(
    labels: &Labels,
    names: &[String],
    comment_of: &dyn Fn(&str) -> Option<&'a str>,
    window: &Window,
    cx: &App,
) -> Div {
    let texts = i18n::t();
    let list = if names.is_empty() {
        weak(labels, texts.config_none, cx)
    } else {
        let rows = names
            .iter()
            .map(|name| {
                vec![
                    cell(name.clone(), Tone::Mono),
                    cell(comment_of(name).unwrap_or_default().to_owned(), Tone::Plain),
                ]
            })
            .collect();
        table(
            labels,
            &[texts.config_column_app, texts.config_rule_comment],
            180.0,
            rows,
            window,
            cx,
        )
    };
    div()
        .flex()
        .flex_col()
        .child(list)
        .child(own_note(labels, texts.config_apps_case_note))
}

fn rules(
    labels: &Labels,
    table_data: &RemapTable,
    index: usize,
    keymap: &Keymap,
    comments: Option<&KeymapComments>,
    window: &Window,
    cx: &App,
) -> Div {
    let texts = i18n::t();
    let rules = rule_rows(keymap);
    if rules.is_empty() {
        return weak(labels, texts.config_no_rules, cx);
    }

    // The column only appears when it has something to say. An always-empty
    // column would cost width on every keymap to serve the rare one.
    let shared = shared_inputs(table_data, index);
    let mut columns = vec![texts.config_rule_input, texts.config_rule_output];
    if !shared.is_empty() {
        columns.push(texts.config_rule_shared);
    }
    columns.push(texts.config_rule_comment);

    let rows = rules
        .iter()
        .map(|(input, output)| {
            let mut row = vec![
                cell(input.clone(), Tone::Mono),
                cell(output.clone(), Tone::Mono),
            ];
            if !shared.is_empty() {
                let owners = shared.get(input);
                row.push(cell(
                    owners.map(|names| names.join(", ")).unwrap_or_default(),
                    Tone::Plain,
                ));
            }
            let comment = comments.and_then(|c| c.rule(input)).unwrap_or_default();
            row.push(cell(comment.to_owned(), Tone::Plain));
            row
        })
        .collect();
    div()
        .flex()
        .flex_col()
        .child(table(labels, &columns, 120.0, rows, window, cx))
        .when(!shared.is_empty(), |pane| {
            pane.child(own_note(labels, texts.config_rule_shared_note))
        })
}

/// The general settings: `[macro]` and `[ime_indicator]`.
pub(super) fn general_pane(
    labels: &Labels,
    table_data: &RemapTable,
    comments: &ConfigComments,
    window: &Window,
    cx: &App,
) -> Div {
    let texts = i18n::t();
    // No pane title — same reasoning as the keymap pane: the breadcrumb
    // already says where you are.
    div()
        .flex()
        .flex_col()
        .pt(px(8.0))
        .child(section(
            labels,
            Icon::Macro,
            texts.config_macro_section,
            "[macro]",
            cx,
        ))
        .child(settings_table(
            labels,
            &macro_rows(table_data, comments),
            window,
            cx,
        ))
        .when(table_data.macro_record.is_some(), |pane| {
            pane.child(recorded_macro(labels, cx))
        })
        .child(section(
            labels,
            Icon::Ime,
            texts.config_ime_indicator,
            "[ime_indicator]",
            cx,
        ))
        .child(settings_table(
            labels,
            &ime_rows(&table_data.ime_indicator, comments),
            window,
            cx,
        ))
        .child(div().h(px(theme::SECTION_GAP)))
}

/// The shared four-column shape for a settings section: what it is, the key
/// in the file, the value in effect, and the user's own note.
fn settings_table(labels: &Labels, rows: &[SettingRow<'_>], window: &Window, cx: &App) -> Div {
    let texts = i18n::t();
    let columns = [
        texts.config_column_item,
        texts.config_column_key,
        texts.config_column_value,
        texts.config_rule_comment,
    ];
    let rows = rows
        .iter()
        .map(|(label, key, value, comment)| {
            vec![
                cell((*label).to_owned(), Tone::Plain),
                cell((*key).to_owned(), Tone::MonoWeak),
                cell(value.clone(), Tone::Mono),
                cell(comment.unwrap_or_default().to_owned(), Tone::Plain),
            ]
        })
        .collect();
    table(labels, &columns, 110.0, rows, window, cx)
}

/// The macro held in memory right now, rendered the way a config macro is so
/// the two read alike (owner decision 2026-07-21).
///
/// Given its own filled box rather than another table row. It is the one
/// value in this window that changes while you watch it, and the surrounding
/// tables all report the file — so looking different is the point, not
/// decoration. The note spells that out, because a reader who takes it for a
/// config value would go looking for it in the file and never find it.
pub(super) fn recorded_macro(labels: &Labels, cx: &App) -> Div {
    let texts = i18n::t();
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .mt(px(NOTE_GAP))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(f32::from(CELL_PAD)))
                .p(px(f32::from(theme::HIGHLIGHT_PAD)))
                .rounded(px(f32::from(theme::HIGHLIGHT_ROUNDING)))
                .border_1()
                .border_color(theme.border)
                .bg(theme::gpui_windows::highlight_fill(theme))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child(labels.text(texts.config_macro_recorded)),
                )
                .child(
                    div()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(theme::HIGHLIGHT_TEXT))
                        .child(labels.text(recorded_macro_text())),
                ),
        )
        .child(own_note(labels, texts.config_macro_recorded_note))
}

/// What `C-` and friends mean. Lives in its own pane beside the rules, which
/// are unreadable without it for anyone who did not write them, and always
/// open — a legend behind a disclosure triangle helps nobody.
///
/// No border or header here: it is a legend, not data, and giving it the same
/// weight as the rule table would make the pane compete with it.
pub(super) fn notation_help(labels: &Labels, cx: &App) -> Div {
    let texts = i18n::t();
    let theme = cx.theme();
    let mut legend = div().flex().flex_col().gap(px(f32::from(CELL_PAD) * 2.0));
    for (prefix, meaning) in [
        ("C-", texts.config_notation_ctrl),
        ("A-", texts.config_notation_alt),
        ("S-", texts.config_notation_shift),
        ("W-", texts.config_notation_win),
    ] {
        legend = legend.child(
            div()
                .flex()
                .child(
                    div()
                        .w(px(60.0))
                        .flex_none()
                        .font_family(theme.mono_font_family.clone())
                        .text_size(theme.mono_font_size)
                        .child(labels.text(prefix)),
                )
                .child(div().flex_1().min_w_0().child(labels.text(meaning))),
        );
    }
    div()
        .flex()
        .flex_col()
        .pt(px(8.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mb(px(NOTE_GAP))
                .child(icon(Icon::Notation).size(px(SECTION_TEXT)))
                .child(
                    div()
                        .text_size(px(SECTION_TEXT))
                        .font_weight(FontWeight::BOLD)
                        .child(labels.text(texts.config_notation_title)),
                ),
        )
        .child(legend)
        .child(
            div()
                .mt(px(NOTE_GAP))
                .child(labels.text(texts.config_notation_sequence)),
        )
        .child(
            div()
                .mt(px(f32::from(CELL_PAD)))
                .mb(px(NOTE_GAP))
                .child(labels.text(texts.config_notation_macro)),
        )
        .child(
            div().flex().child(
                Button::new("help-link")
                    .link()
                    .icon(icon(Icon::Link))
                    .label(texts.config_help_link)
                    .on_click(|_, _, _| {
                        crate::gui::log::action(i18n::t().config_help_link);
                        crate::gui::win32::open_url(i18n::help_url());
                    }),
            ),
        )
}
