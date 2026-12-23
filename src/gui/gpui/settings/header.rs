//! The Explorer-style address bar (v0.4 screen design §2): the folder, the
//! file dropdown over the folder's `*.toml`s with their change marks, and
//! reload. The file list, the path shortening and what the dropdown's
//! entries do are `gui::config_window::files`'s.

use std::path::Path;

use gpui::{Context, Div, Pixels, Role, WeakEntity, Window, canvas, div, prelude::*, px};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
};

use super::SettingsWindow;
use super::parts::{Faces, Labels, icon, text_width};
use crate::gui::config_window::PendingAction;
use crate::gui::config_window::files::{
    elide_path, file_name, open_config_folder, open_in_default_editor, reload_config, switch_file,
};
use crate::gui::gpui::look;
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme;

/// The address bar: folder › file ▾, reload.
///
/// **The folder path is the one thing in this row with no bound on its
/// length.** A deep folder would carry the dropdown past the right edge of
/// the window, where it could not be clicked at all (owner report
/// 2026-08-16). So the path gets the room the row has left over and is
/// shortened to it, Explorer style — the drive and the deepest folders stay.
pub(super) fn address_bar(
    this: &mut SettingsWindow,
    labels: &Labels,
    path: &Path,
    window: &mut Window,
    cx: &mut Context<SettingsWindow>,
) -> Div {
    let texts = i18n::t();
    let editing = this.state.edit.is_some();
    let right = mode_buttons(editing, cx);
    let active = file_name(path);
    let path_box = folder_box(this, labels, path, window, cx);
    let switch = file_switch(this, path, &active, editing);
    let entity = cx.entity().downgrade();
    let theme = cx.theme();

    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .p(px(f32::from(theme::PANEL_PAD)))
        // While editing the band takes the edit colour: the window is not in
        // its ordinary state, and the header is where that is said first.
        .bg(if editing {
            look::edit_mode_fill(theme)
        } else {
            look::chrome_fill(theme)
        })
        .child(icon(Icon::Folder))
        .child(path_box)
        .child(div().text_color(theme.muted_foreground).child("›"))
        // Named as what it is — a box showing one of several values — so the
        // file in use can be read off it without opening it.
        .child(
            div()
                .id("config-file-switch")
                .role(Role::ComboBox)
                .aria_value(active)
                .font_family(theme.mono_font_family.clone())
                .child(switch),
        )
        // Reloading replaces the live table, not the draft; offering it
        // while editing would look like a way to refresh what is on screen.
        .when(!editing, |row| {
            row.child(
                Button::new("config-reload")
                    .ghost()
                    .small()
                    .icon(icon(Icon::Reload))
                    .tooltip(texts.menu_reload)
                    .on_click(|_, _, _| reload_config()),
            )
        })
        // The stretch the path may grow into. The edit button — or Save and
        // Revert — sits past it, at the right edge (screen design §2.4).
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(1.0))
                .child(measure(entity, |this| &mut this.spare_width)),
        )
        .children(right)
}

/// What the right end of the bar offers: Edit, or Save and Revert.
fn mode_buttons(editing: bool, cx: &mut Context<SettingsWindow>) -> Vec<Button> {
    let texts = i18n::t();
    // Reading order Save, Revert (§2.4), in the spot the edit button has
    // while viewing, so the hand does not travel.
    if editing {
        vec![
            Button::new("config-save")
                .primary()
                .icon(icon(Icon::Floppy))
                .label(texts.config_save)
                .on_click(cx.listener(|this, _, _, cx| this.act(PendingAction::Save, cx))),
            Button::new("config-revert")
                .icon(icon(Icon::Revert))
                .label(texts.config_revert)
                .on_click(cx.listener(|this, _, _, cx| this.act(PendingAction::Revert, cx))),
        ]
    } else {
        vec![
            Button::new("config-edit")
                .icon(icon(Icon::Pencil))
                .label(texts.config_edit)
                .on_click(cx.listener(|this, _, _, cx| this.act(PendingAction::Edit, cx))),
        ]
    }
}

/// The folder path, shortened to the room the row has.
fn folder_box(
    this: &SettingsWindow,
    labels: &Labels,
    path: &Path,
    window: &Window,
    cx: &mut Context<SettingsWindow>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let faces = Faces::of(cx);

    let folder = path
        .parent()
        .map(|folder| folder.display().to_string())
        .unwrap_or_default();
    let room = f32::from(this.path_width + this.spare_width);
    let shown = elide_path(&folder, room, |text| {
        f32::from(text_width(window, text, &faces.mono, faces.mono_size))
    });

    // How much room the path has is what the row has left over: the width
    // of the path as drawn plus the empty stretch at the end of the row. The
    // row is only laid out after this function returns, so the two boxes
    // report their widths from the layout, and a change draws the row once
    // more.
    let entity = cx.entity().downgrade();
    div()
        .id("config-folder")
        .relative()
        .flex_none()
        .whitespace_nowrap()
        .font_family(theme.mono_font_family.clone())
        .text_size(theme.mono_font_size)
        .text_color(theme.muted_foreground)
        .child(labels.text(shown.clone()))
        .child(measure(entity, |this| &mut this.path_width))
        // The whole path is a tooltip away when it had to be shortened.
        .when(shown != folder, |path_box| {
            let full = folder.clone();
            path_box.tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(full.clone()).build(window, cx)
            })
        })
}

/// The file dropdown, named after the file in use.
fn file_switch(
    this: &SettingsWindow,
    path: &Path,
    active: &str,
    editing: bool,
) -> impl IntoElement + use<> {
    let texts = i18n::t();
    // The dropdown: every `*.toml` beside the active file — a check on the
    // one in use, ● on any that changed on disk — plus the file actions,
    // which live here rather than as more header icons (owner decision
    // 2026-07-22).
    let changed = this.state.files.is_changed(active);
    let entries: Vec<(String, bool)> = this
        .state
        .files
        .entries()
        .iter()
        .map(|entry| (entry.name.clone(), entry.changed))
        .collect();
    let menu_path = path.to_owned();
    let menu_active = active.to_owned();
    Button::new("config-file")
        .label(if changed && !editing {
            format!("{active} ●")
        } else {
            active.to_owned()
        })
        .dropdown_caret(true)
        // Switching files mid-edit would orphan the draft.
        .disabled(editing)
        .when(editing, |button| button.tooltip(texts.config_switch_locked))
        .when(changed && !editing, |button| {
            button.tooltip(texts.config_file_changed)
        })
        .dropdown_menu(move |mut menu, _, _| {
            let texts = i18n::t();
            for (name, changed) in &entries {
                let current = *name == menu_active;
                let label = if *changed {
                    format!("{name} ●")
                } else {
                    name.clone()
                };
                let path = menu_path.clone();
                let name = name.clone();
                menu = menu.item(PopupMenuItem::new(label).checked(current).on_click(
                    move |_, _, _| {
                        if !current {
                            switch_file(&path, &name);
                        }
                    },
                ));
            }
            let editor_path = menu_path.clone();
            let folder_path = menu_path.clone();
            menu.separator()
                .item(
                    PopupMenuItem::new(texts.config_window_open_in_editor)
                        .icon(icon(Icon::External))
                        .on_click(move |_, _, _| open_in_default_editor(&editor_path)),
                )
                .item(
                    PopupMenuItem::new(texts.config_open_folder)
                        .icon(icon(Icon::Folder))
                        .on_click(move |_, _, _| open_config_folder(&folder_path)),
                )
        })
}

/// An invisible layer over its parent that records the parent's width in the
/// window, and asks for one more drawing when the width changed.
fn measure(
    entity: WeakEntity<SettingsWindow>,
    slot: fn(&mut SettingsWindow) -> &mut Pixels,
) -> impl IntoElement {
    canvas(
        move |bounds, _, cx| {
            let width = bounds.size.width;
            // Deferred: a redraw asked for in the middle of drawing is
            // dropped.
            cx.defer(move |cx| {
                let _ = entity.update(cx, |this, cx| {
                    if *slot(this) != width {
                        *slot(this) = width;
                        cx.notify();
                    }
                });
            });
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}
