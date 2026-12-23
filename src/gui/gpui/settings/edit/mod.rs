//! Edit mode (ADR 0049, v0.4 screen design §4.3 / §6 / §7): the tree with
//! its add/delete/reorder controls, the editable keymap and general panes,
//! the key-notation cells with their live readings, and the footer band for
//! validation and confirmations.
//!
//! **The draft is the only copy of what is being edited.** A text box here
//! is a gpui-component input, which keeps its own text; every change is
//! written straight into the draft, and the boxes are thrown away and made
//! again from the draft whenever its shape changes — a row added, removed or
//! moved, another keymap selected. That way a box can never show row 3's text
//! in what has become row 2.
//!
//! One file per part of the window: `nav` for the tree and the breadcrumb,
//! `keymap` and `general` for the two detail panes, `footer` for the band
//! under them; `cells` and `help` are what the panes are made of. This one
//! keeps the boxes and lays the parts out.

mod cells;
mod footer;
mod general;
mod help;
mod keymap;
mod nav;

use std::collections::HashMap;
use std::time::Instant;

use gpui::{Context, Div, Entity, Subscription, Window, div, prelude::*, px};
use gpui_component::{
    ActiveTheme as _,
    input::{InputEvent, InputState},
    scroll::ScrollableElement as _,
    slider::{SliderEvent, SliderState},
};

use super::parts::Labels;
use super::{SettingsWindow, panes};
use crate::gui::config_window::edit_state::EditState;
use crate::gui::config_window::fields::{Dial, Field, dial_slot, slot};
use crate::gui::config_window::{PendingAction, Selection};
use crate::theme;
use nav::breadcrumb_edit;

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
    /// [`PendingAction`]). Any of them may change the shape of what is
    /// shown, so the boxes are made again afterwards.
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
        change: impl FnOnce(&mut EditState, &mut Selection),
    ) {
        if let Some(edit) = self.state.edit.as_mut() {
            change(edit, &mut self.state.selection);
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
        if edit.capture.is_none() {
            return;
        }
        // Asked directly rather than read from the hook's cache: that cache
        // is a thread_local belonging to the message loop, and this is the
        // GUI thread (ADR 0065). The call is the safe public surface of
        // `window` — no unsafe enters the GUI (invariant 3).
        if edit.finish_capture(Instant::now(), crate::window::query_foreground_exe) {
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
            .w(px(theme::NAV_WIDTH))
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
                .w(px(theme::LEGEND_WIDTH))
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
}
