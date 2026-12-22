//! The settings window, minus its drawing: what WinRemap is currently doing,
//! per keymap, and the draft being edited.
//!
//! **Nothing here names a GUI toolkit** (ADR 0093). This is what any drawing
//! of the window needs and what must not differ between two of them: which
//! entry is selected, the comments beside the rules, the files in the config
//! folder, the draft, and the save transaction. The drawing is `gui::gpui`'s
//! `settings`, and `tests/invariants.rs` keeps the toolkit out of this side.
//!
//! The window shows the *live* table — the one the hook resolves against —
//! rather than re-reading the file, so what is on screen is always what is in
//! effect, and a tray reload is reflected without any refresh of its own.
//! Edit mode works on a file-backed draft instead (ADR 0049).
//!
//! The one thing the live table cannot supply is the comments the user wrote
//! next to their rules, and a long rule list is unreadable without them; those
//! come from a second, formatting-preserving read of the file
//! (`config::comments`), refreshed whenever the table is swapped.
//!
//! * `files` — the config folder's `*.toml`s, their change marks, and what
//!   the address bar's entries do
//! * `labels` — what a keymap is called in the tree and the breadcrumb
//! * `rows` — what the read-only tables say
//! * `notation` — the live reading under a key-notation box

pub(in crate::gui) mod files;
pub(in crate::gui) mod labels;
pub(in crate::gui) mod notation;
pub(in crate::gui) mod rows;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::i18n;
use files::FileList;
use winremap::config::comments::ConfigComments;
use winremap::config::draft::{self, ConfigDraft};
use winremap::keymap::RemapTable;

/// Which entry the left list has selected.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::gui) enum Selection {
    #[default]
    General,
    Keymap(usize),
}

#[derive(Default)]
pub(in crate::gui) struct ConfigWindow {
    pub(in crate::gui) selection: Selection,
    pub(in crate::gui) comments: ConfigComments,
    /// Identifies the table the comments were read for, so the file is only
    /// re-read when a reload swaps in a new one (ADR 0003) rather than on
    /// every drawing. Compared, never dereferenced.
    comments_for: Option<usize>,
    /// The address bar's view of the config folder; see [`FileList`].
    pub(in crate::gui) files: FileList,
    /// `Some` = edit mode (ADR 0049). The window shows the draft, never the
    /// live table, until Save or Revert ends it.
    pub(in crate::gui) edit: Option<EditState>,
}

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
    pub(in crate::gui) target: CaptureTarget,
    pub(in crate::gui) deadline: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::gui) enum CaptureTarget {
    Apps,
    Exclude,
}

/// The grace the capture gives for bringing the target app to the front —
/// pressing the button makes the settings window the foreground app, which
/// is exactly the wrong answer (screen design §6.3).
pub(in crate::gui) const CAPTURE_DELAY: Duration = Duration::from_secs(3);

/// What the footer band is currently asking or reporting (screen design
/// §6.4/§7). One at a time: each replaces the last.
#[derive(Clone)]
pub(in crate::gui) enum Notice {
    ExternalChange,
    SaveFailed(String),
    ConfirmClose,
}

/// What a header or footer button asks for. A value rather than a method per
/// button, so the drawing has one way in ([`ConfigWindow::apply`]) and knows
/// that after any of these the shape of what it shows may have changed.
pub(in crate::gui) enum PendingAction {
    Edit,
    Save,
    Revert,
    Overwrite,
    Reread,
    CloseDiscard,
    /// Dismiss the footer's question without acting on it.
    DismissNotice,
}

impl ConfigWindow {
    /// Performs what a button asked for; see [`PendingAction`].
    pub(in crate::gui) fn apply(&mut self, action: PendingAction, path: &Path) {
        match action {
            PendingAction::Edit | PendingAction::Reread => self.start_edit(path),
            PendingAction::Save => self.save(path, false),
            PendingAction::Overwrite => self.save(path, true),
            PendingAction::Revert => self.revert(),
            PendingAction::CloseDiscard => {
                self.edit = None;
                super::hide_config();
            }
            PendingAction::DismissNotice => {
                if let Some(edit) = self.edit.as_mut() {
                    edit.notice = None;
                }
            }
        }
    }

    /// Reads the file into a fresh draft and enters edit mode (ADR 0049
    /// decision 2: the file, not the live table, is the edit's origin).
    fn start_edit(&mut self, path: &Path) {
        match draft::read(path) {
            Ok((parsed, stamp)) => {
                super::log::action(i18n::t().config_edit);
                self.edit = Some(EditState {
                    original: parsed.clone(),
                    draft: parsed,
                    stamp: Some(stamp),
                    issues: Vec::new(),
                    issue_cursor: 0,
                    notice: None,
                    capture: None,
                });
            }
            Err(error) => super::set_status(&i18n::edit_cannot_start(&error.to_string())),
        }
    }

    fn revert(&mut self) {
        super::log::action(i18n::t().config_revert);
        self.edit = None;
    }

    /// The save transaction (design doc §4): stamp check, re-read, apply the
    /// draft's diff, validate with the same parser the CLI and tray use,
    /// write atomically, reload. Any failure keeps edit mode — the draft is
    /// never the casualty.
    fn save(&mut self, path: &Path, force: bool) {
        let Some(edit) = self.edit.as_mut() else {
            return;
        };
        edit.issues.clear();
        edit.issue_cursor = 0;
        edit.notice = None;
        if !force
            && let (Some(opened), Ok(now)) = (edit.stamp, draft::stamp(path))
            && opened != now
        {
            // Never silently overwrite an outside edit (design doc §6.2).
            edit.notice = Some(Notice::ExternalChange);
            return;
        }
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) => {
                edit.notice = Some(Notice::SaveFailed(error.to_string()));
                return;
            }
        };
        let text = match draft::apply(&source, &edit.original, &edit.draft) {
            Ok(text) => text,
            Err(error) => {
                edit.notice = Some(Notice::SaveFailed(error.to_string()));
                return;
            }
        };
        match winremap::config::parse_str(&text, &crate::layout::current()) {
            Ok(_) => {}
            Err(winremap::config::ConfigError::Invalid(issues)) => {
                edit.issues = issues;
                return;
            }
            Err(other) => {
                edit.notice = Some(Notice::SaveFailed(other.to_string()));
                return;
            }
        }
        if let Err(error) = draft::write_atomic(path, &text) {
            edit.notice = Some(Notice::SaveFailed(error.to_string()));
            return;
        }
        super::log::action(i18n::t().config_save);
        super::set_status(i18n::t().status_saved);
        self.edit = None;
        // The tray reloads it back in: read, atomic swap, stamp (ADR 0003).
        super::request_reload();
    }

    /// Called when the window is asked to close. An unsaved draft turns the
    /// close into a footer confirmation instead (screen design §7.3); a
    /// clean one is discarded silently.
    pub(in crate::gui) fn intercept_close(&mut self) -> bool {
        match self.edit.as_mut() {
            Some(edit) if edit.draft != edit.original => {
                edit.notice = Some(Notice::ConfirmClose);
                true
            }
            _ => {
                self.edit = None;
                false
            }
        }
    }

    /// Whether the detail pane is currently showing a keymap: an index a
    /// reload left dangling shows General instead.
    pub(in crate::gui) fn shows_rules(&self, table: &RemapTable) -> bool {
        matches!(self.selection, Selection::Keymap(index) if table.keymaps.get(index).is_some())
    }

    pub(in crate::gui) fn sync_comments(&mut self, table: Option<&Arc<RemapTable>>, path: &Path) {
        let current = table.map(|table| Arc::as_ptr(table) as usize);
        if current == self.comments_for {
            return;
        }
        self.comments_for = current;
        self.comments = winremap::config::comments::read(path, &crate::layout::current());
    }
}
