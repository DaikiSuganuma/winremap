//! The config folder as the address bar shows it (v0.4 screen design §2):
//! the `*.toml` files with their change marks, how a folder path too long
//! for its row is shortened, and what the bar's entries do. How the bar
//! looks is the drawing layer's (ADR 0093).

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::i18n;
use winremap::config::draft;

/// How stale the folder listing and the change marks may get when the
/// notify watch (ADR 0051) could not start and polling is the fallback.
/// Short enough that an external save shows up while the window is open,
/// long enough that painting stays free of disk access.
const FILE_POLL_INTERVAL: Duration = Duration::from_secs(2);

/// The `*.toml` files beside the active config, with their change marks
/// (v0.4 screen design §2.2–2.3).
#[derive(Default)]
pub(in crate::gui) struct FileList {
    checked: Option<Instant>,
    entries: Vec<FileEntry>,
    /// The stamp each file had when first listed. ● on another file means
    /// "differs from this"; on the active file it means "differs from what
    /// is loaded" — the state the removed timestamps used to convey.
    first_seen: HashMap<String, draft::FileStamp>,
    /// The loaded stamp the marks were computed against, so a reload —
    /// which produces no folder event — still clears the active file's ●.
    loaded_seen: Option<draft::FileStamp>,
}

pub(in crate::gui) struct FileEntry {
    pub(in crate::gui) name: String,
    pub(in crate::gui) changed: bool,
}

impl FileList {
    /// Looks at the folder again if something says it may have changed.
    /// Returns whether it looked, which is the window's cue to draw again.
    pub(in crate::gui) fn refresh(&mut self, path: &Path) -> bool {
        let cue = crate::gui::watch::take_dirty();
        let loaded = crate::gui::loaded_stamp();
        if crate::gui::watch::active() {
            // Event-driven (ADR 0051): the folder is looked at again on a
            // watch cue, on a reload, or the first time — otherwise
            // drawing never touches the disk at all.
            if !cue && loaded == self.loaded_seen && self.checked.is_some() {
                return false;
            }
        } else if !cue
            && let Some(checked) = self.checked
            && checked.elapsed() < FILE_POLL_INTERVAL
        {
            return false;
        }
        self.checked = Some(Instant::now());
        self.loaded_seen = loaded;
        self.entries.clear();
        let Some(folder) = path.parent() else {
            return true;
        };
        let Ok(dir) = std::fs::read_dir(folder) else {
            return true;
        };
        let mut names: Vec<String> = dir
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.to_ascii_lowercase().ends_with(".toml").then_some(name)
            })
            .collect();
        names.sort_by_key(|name| name.to_ascii_lowercase());
        let active = file_name(path);
        for name in names {
            let stamp = draft::stamp(&folder.join(&name)).ok();
            let changed = if name.eq_ignore_ascii_case(&active) {
                matches!((loaded, stamp), (Some(loaded), Some(stamp)) if loaded != stamp)
            } else {
                matches!(
                    (self.first_seen.get(&name), stamp),
                    (Some(first), Some(stamp)) if *first != stamp
                )
            };
            if let Some(stamp) = stamp {
                self.first_seen.entry(name.clone()).or_insert(stamp);
            }
            self.entries.push(FileEntry { name, changed });
        }
        true
    }

    pub(in crate::gui) fn entries(&self) -> &[FileEntry] {
        &self.entries
    }

    pub(in crate::gui) fn is_changed(&self, name: &str) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.name == name && entry.changed)
    }
}

/// Shortens a folder path from the middle until it fits `budget`, Explorer
/// style: the drive stays, the deepest folders stay, and everything dropped in
/// between becomes a single `…`.
///
/// **The two ends are the two things a person actually reads** — which drive
/// this is, and which folder it is. The middle is what a config folder buried
/// under `AppData\Local\Temp\...` has most of, and it is what says least.
///
/// `width` measures a candidate; taking it as an argument keeps this pure, so
/// the shortening can be tested without a font.
pub(in crate::gui) fn elide_path(path: &str, budget: f32, width: impl Fn(&str) -> f32) -> String {
    if width(path) <= budget {
        return path.to_owned();
    }
    let parts: Vec<&str> = path.split('\\').collect();
    // Longest first, so the answer is the most that fits rather than the
    // least. Two parts or fewer have no middle to drop.
    for keep in (1..parts.len().saturating_sub(1)).rev() {
        let candidate = format!(
            "{}\\…\\{}",
            parts[0],
            parts[parts.len() - keep..].join("\\")
        );
        if width(&candidate) <= budget {
            return candidate;
        }
    }
    // Not even the deepest folder fits beside the drive, so the drive goes
    // too and the folder's name is eaten from the front — its tail is the
    // part that tells two sibling folders apart.
    let tail = parts.last().copied().unwrap_or(path);
    let mut from = 0;
    while from < tail.len() {
        let candidate = format!("…{}", &tail[from..]);
        if width(&candidate) <= budget {
            return candidate;
        }
        // On a char boundary: a path can hold any character at all.
        from += 1;
        while from < tail.len() && !tail.is_char_boundary(from) {
            from += 1;
        }
    }
    "…".to_owned()
}

/// The file's name for display; the path up to it is the folder's job.
pub(in crate::gui) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The dropdown's file rows: makes another `*.toml` of the same folder the
/// active config.
///
/// Switching = swap the path, then the ordinary reload path does the loading
/// (ADR 0050). A file that fails to load behaves like any failed reload: the
/// live table stays. The choice also outlives the run, which is what
/// `choose_` means here (ADR 0077).
pub(in crate::gui) fn switch_file(path: &Path, name: &str) {
    let Some(folder) = path.parent() else { return };
    crate::gui::log::action(&i18n::action_switch_file(name));
    crate::gui::choose_config_path(folder.join(name));
    crate::gui::request_reload();
}

/// The dropdown's "open folder": the config's folder, in Explorer.
pub(in crate::gui) fn open_config_folder(path: &Path) {
    let Some(folder) = path.parent() else { return };
    crate::gui::log::action(i18n::t().config_open_folder);
    if !crate::gui::win32::open_folder(folder) {
        crate::notify::error(&i18n::open_folder_failed(&folder.display().to_string()));
    }
}

/// The reload button beside the dropdown.
pub(in crate::gui) fn reload_config() {
    let texts = i18n::t();
    crate::gui::log::action(texts.menu_reload);
    crate::gui::request_reload();
}

/// Hands the file to whatever the user associated with `.toml`. Moved here
/// from the tray when the menu item became "Settings" (owner decision
/// 2026-07-21).
///
/// A failure is reported rather than swallowed: the button doing nothing at
/// all is exactly the bug ADR 0038 came from.
pub(in crate::gui) fn open_in_default_editor(path: &Path) {
    crate::gui::log::action(&i18n::action_open_editor(&path.display().to_string()));
    if !crate::gui::win32::open_in_default_editor(path) {
        crate::notify::error(&i18n::open_editor_failed(&path.display().to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One unit of width per character, so a budget reads as "this many
    /// characters fit". The real measurement is a font galley; what is being
    /// tested here is which characters get to stay.
    fn per_char(text: &str) -> f32 {
        text.chars().count() as f32
    }

    fn elide(path: &str, budget: f32) -> String {
        elide_path(path, budget, per_char)
    }

    #[test]
    fn a_path_that_fits_is_left_alone() {
        assert_eq!(elide(r"C:\winremap", 40.0), r"C:\winremap");
        // Exactly the budget is a fit, not a near miss.
        assert_eq!(elide(r"C:\winremap", 11.0), r"C:\winremap");
    }

    /// The shape the owner's own folder has: a deep path whose two ends are
    /// the only parts worth reading (report 2026-08-16).
    #[test]
    fn a_deep_path_keeps_the_drive_and_the_deepest_folders() {
        let path = r"C:\Users\suganuma\AppData\Local\Temp\claude\scratchpad\appdata\winremap";
        assert_eq!(elide(path, 30.0), r"C:\…\appdata\winremap");
        // A wider window keeps more of the tail, not more of the middle.
        assert_eq!(
            elide(path, 40.0),
            r"C:\…\claude\scratchpad\appdata\winremap"
        );
    }

    /// Nothing structural fits, so the drive goes too and the folder's name
    /// is eaten from the front — the end of it is what tells two sibling
    /// folders apart.
    #[test]
    fn a_hopeless_budget_keeps_the_end_of_the_folder_name() {
        let path = r"C:\Users\suganuma\AppData\winremap";
        assert_eq!(elide(path, 6.0), "…remap");
        assert_eq!(elide(path, 0.0), "…");
    }

    /// A folder name with no separator at all still shortens rather than
    /// overflowing.
    #[test]
    fn a_path_of_one_piece_is_still_shortened() {
        assert_eq!(elide("averylongfoldername", 6.0), "…rname");
    }

    /// Multi-byte characters are the ordinary case in a Japanese user's
    /// folder, and slicing one in half would panic.
    #[test]
    fn a_japanese_folder_name_is_cut_on_a_character_boundary() {
        let elided = elide(r"C:\ユーザー\設定フォルダー", 5.0);
        assert!(
            elided.chars().count() as f32 <= 5.0,
            "{elided} is wider than the budget"
        );
        assert!(elided.starts_with('…'), "{elided} should say it was cut");
    }
}
