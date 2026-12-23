//! Putting a config file into force: the one procedure behind startup and
//! every reload (ADR 0096).
//!
//! What differs between the two stays with the caller — startup aborts on an
//! error, a reload keeps going on the previous table and says so.

use std::path::Path;
use std::sync::Arc;

use winremap::config::{self, ConfigError};

use crate::{gui, hook, layout, sender};

/// Reads `path` and swaps the live table for it. Returns how many keymaps it
/// holds, which the tray's tooltip reports.
///
/// On an error nothing has changed: the table, the pacing and the "loaded"
/// stamp are still the previous file's (config-spec §4).
///
/// Must run on the main thread: which key `;` is depends on the keyboard,
/// and Windows answers that per thread (ADR 0063). Asked every time, so that
/// a reload also picks up a swapped keyboard.
pub fn load(path: &Path, macro_delay_override: Option<u32>) -> Result<usize, ConfigError> {
    let keyboard = layout::refresh();
    let table = config::load(path, &keyboard)?;
    let keymap_count = table.keymaps.len();
    // Precedence: --macro-delay > config's macro_delay_ms > 0 (ADR 0019).
    sender::set_macro_delay(macro_delay_override.unwrap_or(table.macro_delay_ms));
    // Atomic swap: in-flight key events keep the old table, the next event
    // sees the new one — no gap (ADR 0003).
    hook::REMAP_TABLE.store(Some(Arc::new(table)));
    gui::mark_config_loaded();
    Ok(keymap_count)
}
