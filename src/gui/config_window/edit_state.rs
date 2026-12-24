//! What edit mode holds and what its buttons do to it (ADR 0049).
//!
//! The drawing calls these and nothing else: which keymap is selected after
//! one is deleted, or what "all applications" does to the list, is the
//! window's behaviour, and it can be checked here without a window.
//!
//! Every operation takes the keymap by index and ignores one that is not
//! there. An index comes from the last drawing, and the draft may have
//! changed shape since.

use std::path::Path;
use std::time::{Duration, Instant};

use super::Selection;
use winremap::config::draft::{self, ConfigDraft, KeymapDraft, RuleDraft};
use winremap::keymap::Layout;

/// Everything edit mode holds: the draft being edited, the pristine copy the
/// save diffs against (ADR 0036 — untouched lines must stay untouched), and
/// the file identity for the external-change check.
pub(in crate::gui) struct EditState {
    original: ConfigDraft,
    pub(in crate::gui) draft: ConfigDraft,
    stamp: Option<draft::FileStamp>,
    /// Validation results of the last failed save attempt (screen design
    /// §6.4).
    pub(in crate::gui) issues: Vec<winremap::config::Issue>,
    pub(in crate::gui) issue_cursor: usize,
    pub(in crate::gui) notice: Option<Notice>,
    /// A running foreground capture (B4): which keymap asked, and when the
    /// countdown fires.
    pub(in crate::gui) capture: Option<Capture>,
}

pub(in crate::gui) struct Capture {
    pub(in crate::gui) keymap: usize,
    /// Which of the keymap's two lists the captured exe lands on — both carry
    /// the button, and only the one that was pressed may count down.
    pub(in crate::gui) target: AppList,
    pub(in crate::gui) deadline: Instant,
}

/// One of the two lists of exe names a keymap has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::gui) enum AppList {
    Apps,
    Exclude,
}

impl AppList {
    fn of(self, keymap: &mut KeymapDraft) -> &mut Vec<String> {
        match self {
            Self::Apps => &mut keymap.application,
            Self::Exclude => &mut keymap.exclude,
        }
    }
}

/// The grace the capture gives for bringing the target app to the front —
/// pressing the button makes the settings window the foreground app, which
/// is exactly the wrong answer (screen design §6.3).
const CAPTURE_DELAY: Duration = Duration::from_secs(3);

/// What the footer band is currently asking or reporting (screen design
/// §6.4/§7). One at a time: each replaces the last.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(in crate::gui) enum Notice {
    ExternalChange,
    SaveFailed(String),
    ConfirmClose,
}

impl EditState {
    pub(super) fn new(parsed: ConfigDraft, stamp: draft::FileStamp) -> Self {
        Self {
            original: parsed.clone(),
            draft: parsed,
            stamp: Some(stamp),
            issues: Vec::new(),
            issue_cursor: 0,
            notice: None,
            capture: None,
        }
    }

    /// Whether the draft holds anything the file does not.
    pub(super) fn is_dirty(&self) -> bool {
        self.draft != self.original
    }

    /// Appends an empty keymap and selects it.
    pub(in crate::gui) fn add_keymap(&mut self, selection: &mut Selection) {
        self.draft.keymaps.push(KeymapDraft::default());
        *selection = Selection::Keymap(self.draft.keymaps.len() - 1);
    }

    /// Deletes a keymap and selects the one that took its place — the last
    /// one if it was last, General if it was the only one.
    pub(in crate::gui) fn remove_keymap(&mut self, index: usize, selection: &mut Selection) {
        let keymaps = &mut self.draft.keymaps;
        if index >= keymaps.len() {
            return;
        }
        keymaps.remove(index);
        // The capture follows the keymap that asked, and ends with it.
        self.capture = self.capture.take().and_then(|mut capture| {
            if capture.keymap > index {
                capture.keymap -= 1;
            } else if capture.keymap == index {
                return None;
            }
            Some(capture)
        });
        *selection = match keymaps.len().checked_sub(1) {
            Some(last) => Selection::Keymap(index.min(last)),
            None => Selection::General,
        };
    }

    /// Swaps a keymap with the one above it; the selection goes with it.
    pub(in crate::gui) fn move_keymap_up(&mut self, index: usize, selection: &mut Selection) {
        if index > 0 && index < self.draft.keymaps.len() {
            self.swap_keymaps(index - 1, index);
            *selection = Selection::Keymap(index - 1);
        }
    }

    /// Swaps a keymap with the one below it; the selection goes with it.
    pub(in crate::gui) fn move_keymap_down(&mut self, index: usize, selection: &mut Selection) {
        if index + 1 < self.draft.keymaps.len() {
            self.swap_keymaps(index, index + 1);
            *selection = Selection::Keymap(index + 1);
        }
    }

    fn swap_keymaps(&mut self, a: usize, b: usize) {
        self.draft.keymaps.swap(a, b);
        if let Some(capture) = self.capture.as_mut() {
            if capture.keymap == a {
                capture.keymap = b;
            } else if capture.keymap == b {
                capture.keymap = a;
            }
        }
    }

    pub(in crate::gui) fn add_app(&mut self, keymap: usize, list: AppList) {
        if let Some(keymap) = self.draft.keymaps.get_mut(keymap) {
            list.of(keymap).push(String::new());
        }
    }

    pub(in crate::gui) fn remove_app(&mut self, keymap: usize, list: AppList, row: usize) {
        if let Some(keymap) = self.draft.keymaps.get_mut(keymap) {
            let apps = list.of(keymap);
            if row < apps.len() {
                apps.remove(row);
            }
        }
    }

    /// Points the keymap at every application. Replaces the list rather than
    /// appending: `"*"` beside exe names is a validation error, not a wider
    /// list (config-spec §3).
    pub(in crate::gui) fn target_all_apps(&mut self, keymap: usize) {
        if let Some(keymap) = self.draft.keymaps.get_mut(keymap) {
            keymap.application = vec!["*".to_owned()];
        }
    }

    pub(in crate::gui) fn add_rule(&mut self, keymap: usize) {
        if let Some(keymap) = self.draft.keymaps.get_mut(keymap) {
            keymap.rules.push(RuleDraft::default());
        }
    }

    pub(in crate::gui) fn remove_rule(&mut self, keymap: usize, row: usize) {
        if let Some(keymap) = self.draft.keymaps.get_mut(keymap)
            && row < keymap.rules.len()
        {
            keymap.rules.remove(row);
        }
    }

    /// Starts the countdown to reading the foreground app into `target`.
    pub(in crate::gui) fn start_capture(&mut self, keymap: usize, target: AppList, now: Instant) {
        self.capture = Some(Capture {
            keymap,
            target,
            deadline: now + CAPTURE_DELAY,
        });
    }

    /// Fires the capture if its countdown has run out: the app in front goes
    /// on the list that asked, unless it is already there or has no name to
    /// give (an elevated window denies the query). Returns whether it fired.
    ///
    /// `foreground` is only asked when the time has come.
    pub(in crate::gui) fn finish_capture(
        &mut self,
        now: Instant,
        foreground: impl FnOnce() -> String,
    ) -> bool {
        let Some(capture) = self.capture.take_if(|capture| capture.deadline <= now) else {
            return false;
        };
        let exe = foreground();
        if let Some(keymap) = self.draft.keymaps.get_mut(capture.keymap) {
            let list = capture.target.of(keymap);
            if !exe.is_empty() && !list.iter().any(|app| app.eq_ignore_ascii_case(&exe)) {
                list.push(exe);
            }
        }
        true
    }

    /// The save transaction up to the file (design doc §4): stamp check,
    /// re-read, apply the draft's diff, validate with the same parser the CLI
    /// and tray use, write atomically. Returns whether the file was written;
    /// if not, `notice` or `issues` says why, and the draft is untouched.
    pub(super) fn write(&mut self, path: &Path, force: bool, keyboard: &Layout) -> bool {
        self.issues.clear();
        self.issue_cursor = 0;
        self.notice = None;
        if !force
            && let (Some(opened), Ok(now)) = (self.stamp, draft::stamp(path))
            && opened != now
        {
            // Never silently overwrite an outside edit (design doc §6.2).
            self.notice = Some(Notice::ExternalChange);
            return false;
        }
        match self.write_text(path, keyboard) {
            Ok(()) => true,
            Err(Refusal::Invalid(issues)) => {
                self.issues = issues;
                false
            }
            Err(Refusal::Failed(reason)) => {
                self.notice = Some(Notice::SaveFailed(reason));
                false
            }
        }
    }

    fn write_text(&self, path: &Path, keyboard: &Layout) -> Result<(), Refusal> {
        let source = std::fs::read_to_string(path).map_err(Refusal::failed)?;
        let text = draft::apply(&source, &self.original, &self.draft).map_err(Refusal::failed)?;
        match winremap::config::parse_str(&text, keyboard) {
            Ok(_) => {}
            Err(winremap::config::ConfigError::Invalid(issues)) => {
                return Err(Refusal::Invalid(issues));
            }
            Err(other) => return Err(Refusal::failed(other)),
        }
        draft::write_atomic(path, &text).map_err(Refusal::failed)
    }
}

/// Why a save did not reach the file.
enum Refusal {
    /// The result would not load; each issue points at a line.
    Invalid(Vec<winremap::config::Issue>),
    Failed(String),
}

impl Refusal {
    fn failed(error: impl std::fmt::Display) -> Self {
        Self::Failed(error.to_string())
    }
}
