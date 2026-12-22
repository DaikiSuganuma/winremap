//! What a keymap is called in the navigation tree and the breadcrumb
//! (v0.4 screen design §3, §4.1): its `name`, or its target when it has
//! none — for a compiled keymap and for one still being edited.

use crate::i18n;
use winremap::config::draft::KeymapDraft;
use winremap::keymap::{AppFilter, Keymap};

/// List label for a draft keymap; mirrors `keymap_label` for compiled ones.
pub(in crate::gui) fn keymap_draft_label(keymap: &KeymapDraft) -> String {
    let texts = i18n::t();
    if !keymap.name.is_empty() {
        return keymap.name.clone();
    }
    if keymap.application.iter().any(|app| app == "*") {
        return texts.config_apps_all.to_owned();
    }
    if keymap.application.is_empty() {
        return texts.config_none.to_owned();
    }
    keymap.application.join(", ")
}

/// List entry text: the section's `name`, or its target when it has none.
pub(in crate::gui) fn keymap_label(keymap: &Keymap) -> String {
    if !keymap.name.is_empty() {
        return keymap.name.clone();
    }
    match &keymap.apps {
        AppFilter::All { .. } => i18n::t().config_apps_all.to_owned(),
        AppFilter::Names(names) => names.join(", "),
    }
}
