//! What surrounds the detail pane, in viewing and editing alike: the
//! navigation tree, the breadcrumb, and the three columns they stand in.

use gpui::{App, Context, Div, FontWeight, Role, SharedString, Stateful, div, prelude::*, px};
use gpui_component::{ActiveTheme as _, scroll::ScrollableElement as _};

use super::SettingsWindow;
use super::parts::{Labels, icon, weak};
use crate::gui::config_window::Selection;
use crate::gui::config_window::labels::keymap_label;
use crate::gui::gpui::look;
use crate::gui::icons::Icon;
use crate::i18n;
use crate::theme::{self, CELL_PAD};
use winremap::keymap::RemapTable;

/// The navigation tree (v0.4 screen design §3): icons, an indent for the
/// keymaps under their heading, no expand/collapse.
pub(super) fn nav_list(
    selection: Selection,
    labels: &Labels,
    table: &RemapTable,
    cx: &mut Context<SettingsWindow>,
) -> Div {
    let selected = match selection {
        Selection::Keymap(index) => Some(index),
        Selection::General => None,
    };
    let names = table
        .keymaps
        .iter()
        .map(|keymap| keymap_label(keymap).into())
        .collect();
    nav_tree(selected, names, labels, cx)
}

/// General, the group heading, and one entry per keymap — the live table's
/// or the draft's.
pub(super) fn nav_tree(
    selected: Option<usize>,
    names: Vec<SharedString>,
    labels: &Labels,
    cx: &mut Context<SettingsWindow>,
) -> Div {
    let texts = i18n::t();
    let mut list = div()
        .flex()
        .flex_col()
        .pt(px(theme::NAV_TOP_GAP))
        .child(nav_row(
            "nav-general",
            selected.is_none(),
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
                .mt(px(theme::NAV_HEADING_GAP))
                .pl(px(theme::NAV_ROW_PAD))
                .h(px(theme::NAV_ROW_HEIGHT))
                .font_weight(FontWeight::BOLD)
                .child(icon(Icon::Keyboard))
                .child(labels.text(texts.config_keymaps)),
        );
    if names.is_empty() {
        list = list.child(weak(labels, texts.config_no_keymaps, cx));
    }
    for (index, name) in names.into_iter().enumerate() {
        list = list.child(nav_row(
            ("nav-keymap", index),
            selected == Some(index),
            true,
            Icon::Apps,
            name,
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
    let selection_fill = look::sidebar_selection_fill(theme);
    let hover_fill = look::sidebar_hover_fill(theme);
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
        .px(px(theme::NAV_ROW_PAD))
        .rounded(px(theme::MARK_ROUNDING))
        .cursor_pointer()
        .when(indented, |row| {
            row.pl(px(theme::NAV_ROW_PAD + theme::NAV_INDENT))
        })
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
/// screen design §4.1) — a keymap's name, or General. Display only; the tree
/// does the moving.
pub(super) fn crumbs(labels: &Labels, keymap: Option<String>, cx: &App) -> Div {
    let texts = i18n::t();
    let crumbs = div()
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .pt(px(f32::from(CELL_PAD)))
        .child(weak(labels, texts.config_breadcrumb_root, cx))
        .child(weak(labels, ">", cx));
    match keymap {
        Some(name) => crumbs
            .child(weak(labels, texts.config_keymaps, cx))
            .child(weak(labels, ">", cx))
            .child(labels.text(name)),
        None => crumbs.child(labels.text(texts.config_general)),
    }
}

/// The three columns under the address bar: the tree, the breadcrumb over
/// the detail pane, and — beside a rule list only — the notation legend.
///
/// Only alongside a rule list, the one thing it explains: on the general page
/// it would be a legend for nothing. Explorer's details pane behaves the same
/// way.
pub(super) struct Columns {
    /// Viewing and editing scroll separately, as two different pages do.
    pub editing: bool,
    pub tree: Div,
    pub breadcrumb: Div,
    pub detail: Div,
    pub legend: Option<Div>,
}

pub(super) fn columns(parts: Columns, cx: &App) -> Div {
    let Columns {
        editing,
        tree,
        breadcrumb,
        detail,
        legend,
    } = parts;
    let pad = px(f32::from(theme::PANEL_PAD));
    let border = cx.theme().border;
    let side = |width: f32| div().w(px(width)).flex_none().h_full().border_color(border);
    // Named, because the default id is the line of code that asked for the
    // scroll bar: areas made on one line would share one scroll position.
    let scroll_id = |area: &'static str| (area, usize::from(editing));
    let scrolled = |area: &'static str, content: Div| {
        div()
            .size_full()
            .px(pad)
            .overflow_y_scrollbar()
            .id(scroll_id(area))
            .child(content)
    };
    let centre = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(pad)
        .child(breadcrumb)
        .child(
            div().flex_1().min_h_0().child(
                div()
                    .size_full()
                    .overflow_y_scrollbar()
                    .id(scroll_id("scroll-detail"))
                    .child(detail),
            ),
        );
    div()
        .flex()
        .flex_1()
        // Without this a flex child refuses to be shorter than its content,
        // and the panes would never need to scroll.
        .min_h_0()
        .child(
            side(theme::NAV_WIDTH)
                .border_r_1()
                .child(scrolled("scroll-tree", tree)),
        )
        .child(centre)
        .children(legend.map(|legend| {
            side(theme::LEGEND_WIDTH)
                .border_l_1()
                .child(scrolled("scroll-legend", legend))
        }))
}
