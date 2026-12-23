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
//! * `edit_state` — the draft, what the edit buttons do to it, and saving
//! * `fields` — which value of the draft a control edits
//! * `files` — the config folder's `*.toml`s, their change marks, and what
//!   the address bar's entries do
//! * `labels` — what a keymap is called in the tree and the breadcrumb
//! * `rows` — what the read-only tables say
//! * `notation` — the live reading under a key-notation box

pub(in crate::gui) mod edit_state;
pub(in crate::gui) mod fields;
pub(in crate::gui) mod files;
pub(in crate::gui) mod labels;
pub(in crate::gui) mod notation;
pub(in crate::gui) mod rows;

use std::path::Path;
use std::sync::Arc;

use crate::i18n;
use edit_state::{EditState, Notice};
use files::FileList;
use winremap::config::comments::ConfigComments;
use winremap::config::draft;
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
                self.edit = Some(EditState::new(parsed, stamp));
            }
            Err(error) => super::set_status(&i18n::edit_cannot_start(&error.to_string())),
        }
    }

    fn revert(&mut self) {
        super::log::action(i18n::t().config_revert);
        self.edit = None;
    }

    /// Saves ([`EditState::write`]) and has the result loaded. Any failure
    /// keeps edit mode — the draft is never the casualty.
    fn save(&mut self, path: &Path, force: bool) {
        let Some(edit) = self.edit.as_mut() else {
            return;
        };
        if !edit.write(path, force, &crate::layout::current()) {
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
            Some(edit) if edit.is_dirty() => {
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

#[cfg(test)]
mod tests;
