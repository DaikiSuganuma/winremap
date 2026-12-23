//! The GUI thread, and everything the windows know that is not drawing.
//!
//! Two layers (ADR 0093):
//!
//! * **This module and its siblings name no GUI toolkit.** Which windows are
//!   wanted, the log's buffer, the settings window's state and its save
//!   transaction, the folder watch.
//! * **`gpui` is the drawing layer** — the toolkit's loop and the windows it
//!   draws from the above. The one line below that says `use gpui as host`
//!   is where another drawing layer would be put in.
//!
//! Properties that matter more than the UI itself:
//!
//! * The hook never touches this. Log lines arrive from `drain_debug_log` on
//!   the message loop, which is already outside the callback (ADR 0016), so no
//!   locking is added to the latency-critical path (AGENTS.md invariant 2).
//! * The loop runs on its own thread, so opening or closing a window cannot
//!   stall the message loop that services the hook. The loop itself is never
//!   torn down; it could never be rebuilt (ADR 0032).
//! * With every window closed nothing is scheduled, so the thread sleeps.
//! * The only things ever written are the config file and the one line
//!   recording which config file that is (ADR 0077). Logs stay in memory
//!   (invariant 6).
//! * No `unsafe` in this file: what a toolkit cannot express — per-size
//!   window icons, handing the config file to the shell — lives in `win32`
//!   (invariant 3, ADR 0038). `win32` also serves the tray, which is not part
//!   of the GUI but needs the same "load the face drawn at this exact size"
//!   call (ADR 0080); it is re-exported below rather than duplicated behind a
//!   second entry on the unsafe allowlist.

mod config_window;
mod gpui;
// The drawing layer in use. It owes this module two functions: `run_loop`,
// which runs the toolkit's loop on the calling thread and shows whatever the
// flags below ask for, and `wake`, which any thread may call to have the
// running loop look at those flags again.
use gpui as host;
mod icons;
pub mod log;
mod state;
mod watch;
mod win32;

pub(crate) use state::choose_config_path;
pub use state::{
    active_config_path, loaded_stamp, mark_config_loaded, mark_started, set_config_memory,
    set_config_path, set_status, started_at, status,
};
pub use win32::load_notification_icon;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::i18n;

/// Whether the event-loop thread exists. Once started it runs for the rest of
/// the process — see the module docs.
static LOOP_RUNNING: AtomicBool = AtomicBool::new(false);

/// The settings window is showing.
static CONFIG_OPEN: AtomicBool = AtomicBool::new(false);

/// Set by `open_config`, consumed by the drawing layer when it next brings
/// its windows in line with these flags.
static FOCUS_CONFIG: AtomicBool = AtomicBool::new(false);

/// The settings window asked for a reload. It cannot do one itself: the tray
/// icon and its tooltip belong to the thread that created them, so the request
/// is picked up by the message loop instead.
static RELOAD_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Asks the message loop for a reload; see `RELOAD_REQUESTED`. The wake is
/// what makes the button feel immediate — that loop is blocked in
/// `GetMessageW` whenever the user is not typing.
pub fn request_reload() {
    RELOAD_REQUESTED.store(true, Ordering::SeqCst);
    crate::hook::wake_message_loop();
}

/// Consumed by the message loop once per pass.
pub fn take_reload_request() -> bool {
    RELOAD_REQUESTED.swap(false, Ordering::SeqCst)
}

/// Hides the settings window (close = hide, ADR 0032). For the footer's
/// "close without saving" — the ordinary close goes through the window.
pub(crate) fn hide_config() {
    CONFIG_OPEN.store(false, Ordering::SeqCst);
    log::action(&i18n::action_closed(i18n::t().config_window_title));
    // The window may be asking for this itself (the footer's "Close" on an
    // unsaved draft), and the loop acts on a flag only when woken.
    host::wake();
}

/// Opens the settings window, or brings it to the front if it is already up.
pub fn open_config() {
    log::action(i18n::t().menu_settings);
    CONFIG_OPEN.store(true, Ordering::SeqCst);
    FOCUS_CONFIG.store(true, Ordering::SeqCst);
    ensure_loop();
}

/// Opens the log window. Debug logging stays on for as long as it is up.
pub fn open_log() {
    // After request_open: opening a closed window clears the buffer, so the
    // action line has to land on the fresh one.
    log::request_open();
    log::action(i18n::t().menu_log);
    ensure_loop();
}

/// Starts the GUI thread on first use, or wakes the running one so that it
/// acts on the pending open.
fn ensure_loop() {
    if LOOP_RUNNING.load(Ordering::SeqCst) {
        host::wake();
        return;
    }

    // Its own thread, so the message loop keeps servicing the hook while a
    // window is up. If the thread cannot start, undo the pending requests
    // rather than leaving debug logging stuck on.
    LOOP_RUNNING.store(true, Ordering::SeqCst);
    let spawned = std::thread::Builder::new()
        .name("winremap-gui".to_owned())
        .spawn(run_gui_thread);
    if spawned.is_err() {
        LOOP_RUNNING.store(false, Ordering::SeqCst);
        CONFIG_OPEN.store(false, Ordering::SeqCst);
        FOCUS_CONFIG.store(false, Ordering::SeqCst);
        log::on_closed();
    }
}

/// The GUI thread's whole life: the toolkit's loop, then the bookkeeping for
/// a loop that is gone.
fn run_gui_thread() {
    host::run_loop();

    // Only reached if the loop failed to start or died. Nothing may set
    // `LOOP_RUNNING` back to false while a loop is alive — a second
    // toolkit loop in this process is exactly the error this avoids.
    LOOP_RUNNING.store(false, Ordering::SeqCst);
    CONFIG_OPEN.store(false, Ordering::SeqCst);
    log::on_closed();
}

#[cfg(test)]
mod tests;
