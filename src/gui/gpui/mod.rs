//! The drawing layer: gpui's loop and the two windows it opens (ADR 0089).
//!
//! **This directory is the only place in WinRemap that names a GUI toolkit**
//! (ADR 0093) — `gpui`, `gpui-component` and the crates that come with them.
//! `tests/invariants.rs` holds that line. Everything a window *knows* or
//! *does* lives outside it, toolkit-free: which windows are wanted
//! (`gui/mod.rs`), the log's buffer (`gui/log.rs`), the settings window's
//! state and its save transaction (`gui/config_window`), the sizes
//! (`theme.rs`). What is here only draws that and turns clicks into calls
//! on it.
//!
//! So trying another toolkit means writing a sibling of this directory with
//! the same two entry points and changing one `use` in `gui/mod.rs`. It does
//! not mean swapping widgets one at a time: the boxes and sliders in
//! `settings/edit.rs` are held the way gpui-component wants them held.
//!
//! * `host` — the loop, the wake channel, opening and removing windows
//! * `log_window` — the log
//! * `settings` — the settings window
//! * `look` — the colours, taken from the toolkit's theme

mod host;
mod log_window;
mod look;
mod settings;

pub(super) use host::{run_loop, wake};

/// An icon of WinRemap's own set, drawn from its SVG in the colour of the
/// text around it.
fn icon(icon: crate::gui::icons::Icon) -> gpui_component::Icon {
    gpui_component::Icon::default().data(icon.svg())
}
