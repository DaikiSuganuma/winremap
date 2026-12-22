//! The Explorer-style address bar (v0.4 screen design §2), on gpui: the
//! folder, the file dropdown over the folder's `*.toml`s with their change
//! marks, and reload. The egui counterpart is `address_bar.rs`, which also
//! owns what the two share — the file list, the path shortening, and what
//! the dropdown's entries do.

use std::path::Path;

use gpui::{Context, Div, Pixels, Role, WeakEntity, Window, canvas, div, prelude::*, px};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    menu::{DropdownMenu as _, PopupMenuItem},
};

use super::super::super::icons::Icon;
use super::super::PendingAction;
use super::super::address_bar::{
    elide_path, file_name, open_config_folder, open_in_default_editor, reload_config, switch_file,
};
use super::SettingsWindow;
use super::parts::{Faces, Labels, icon, text_width};
use crate::i18n;
use crate::theme::{self, gpui_windows as look};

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
    // Reading order Save, Revert (§2.4), in the spot the edit button has
    // while viewing, so the hand does not travel.
    let right: Vec<Button> = if editing {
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
    };
    let theme = cx.theme();
    let faces = Faces::of(cx);
    let active = file_name(path);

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
    let path_box = div()
        .id("config-folder")
        .relative()
        .flex_none()
        .whitespace_nowrap()
        .font_family(theme.mono_font_family.clone())
        .text_size(theme.mono_font_size)
        .text_color(theme.muted_foreground)
        .child(labels.text(shown.clone()))
        .child(measure(entity.clone(), |this| &mut this.path_width))
        // The whole path is a tooltip away when it had to be shortened.
        .when(shown != folder, |path_box| {
            let full = folder.clone();
            path_box.tooltip(move |window, cx| {
                gpui_component::tooltip::Tooltip::new(full.clone()).build(window, cx)
            })
        });

    // The dropdown: every `*.toml` beside the active file — a check on the
    // one in use, ● on any that changed on disk — plus the file actions,
    // which live here rather than as more header icons (owner decision
    // 2026-07-22).
    let changed = this.state.files.is_changed(&active);
    let entries: Vec<(String, bool)> = this
        .state
        .files
        .entries()
        .iter()
        .map(|entry| (entry.name.clone(), entry.changed))
        .collect();
    let menu_path = path.to_owned();
    let menu_active = active.clone();
    let switch = Button::new("config-file")
        .label(if changed && !editing {
            format!("{active} ●")
        } else {
            active.clone()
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
        });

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
