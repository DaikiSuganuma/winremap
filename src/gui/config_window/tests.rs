//! What the edit buttons do, without a window: each operation at the ends of
//! its list, on an index that is no longer there, and the save transaction
//! against a real file.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::Selection;
use super::edit_state::{AppList, EditState, Notice};
use super::fields::{Field, slot};
use winremap::config::draft;
use winremap::keymap::Layout;

const THREE: &str = r#"# the user's own comment
[[keymap]]
name = "a"
application = ["a.exe"]
[keymap.remap]
"C-h" = "Back" # delete
"C-d" = "Delete"

[[keymap]]
name = "b"
application = ["b.exe"]
[keymap.remap]

[[keymap]]
name = "c"
application = ["c.exe"]
[keymap.remap]
"#;

/// A config file of its own per test, removed with it.
struct TempConfig(PathBuf);

impl TempConfig {
    fn new(test: &str, text: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("winremap-{}-{test}.toml", std::process::id()));
        std::fs::write(&path, text).unwrap();
        Self(path)
    }

    fn text(&self) -> String {
        std::fs::read_to_string(&self.0).unwrap()
    }

    fn edit(&self) -> EditState {
        let (parsed, stamp) = draft::read(&self.0).unwrap();
        EditState::new(parsed, stamp)
    }
}

impl Drop for TempConfig {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn editing(test: &str) -> EditState {
    TempConfig::new(test, THREE).edit()
}

fn names(edit: &EditState) -> Vec<&str> {
    edit.draft.keymaps.iter().map(|k| k.name.as_str()).collect()
}

#[test]
fn an_added_keymap_is_empty_last_and_selected() {
    let mut edit = editing("add");
    let mut selection = Selection::Keymap(0);
    edit.add_keymap(&mut selection);
    assert_eq!(names(&edit), ["a", "b", "c", ""]);
    assert!(selection == Selection::Keymap(3));
    assert!(edit.is_dirty());
}

#[test]
fn removing_a_keymap_selects_what_took_its_place() {
    let mut edit = editing("remove");
    let mut selection = Selection::Keymap(1);
    edit.remove_keymap(1, &mut selection);
    assert_eq!(names(&edit), ["a", "c"]);
    assert!(selection == Selection::Keymap(1));

    // The last one: the selection falls back to the new last.
    edit.remove_keymap(1, &mut selection);
    assert!(selection == Selection::Keymap(0));

    // The only one: nothing is left to select.
    edit.remove_keymap(0, &mut selection);
    assert!(edit.draft.keymaps.is_empty());
    assert!(selection == Selection::General);

    // Gone already.
    edit.remove_keymap(0, &mut selection);
    assert!(selection == Selection::General);
}

#[test]
fn moving_a_keymap_takes_the_selection_with_it_and_stops_at_the_ends() {
    let mut edit = editing("move");
    let mut selection = Selection::Keymap(0);
    edit.move_keymap_up(0, &mut selection);
    assert_eq!(names(&edit), ["a", "b", "c"]);
    assert!(selection == Selection::Keymap(0));

    edit.move_keymap_down(0, &mut selection);
    edit.move_keymap_down(1, &mut selection);
    assert_eq!(names(&edit), ["b", "c", "a"]);
    assert!(selection == Selection::Keymap(2));

    edit.move_keymap_down(2, &mut selection);
    assert_eq!(names(&edit), ["b", "c", "a"]);
    assert!(selection == Selection::Keymap(2));

    edit.move_keymap_up(2, &mut selection);
    assert_eq!(names(&edit), ["b", "a", "c"]);
    assert!(selection == Selection::Keymap(1));
}

#[test]
fn moving_there_and_back_leaves_nothing_to_save() {
    let mut edit = editing("there-and-back");
    let mut selection = Selection::Keymap(0);
    edit.move_keymap_down(0, &mut selection);
    assert!(edit.is_dirty());
    edit.move_keymap_up(1, &mut selection);
    assert!(!edit.is_dirty());
}

#[test]
fn each_app_list_is_edited_on_its_own() {
    let mut edit = editing("apps");
    edit.add_app(0, AppList::Apps);
    edit.add_app(0, AppList::Exclude);
    assert_eq!(edit.draft.keymaps[0].application, ["a.exe", ""]);
    assert_eq!(edit.draft.keymaps[0].exclude, [""]);

    edit.remove_app(0, AppList::Apps, 0);
    assert_eq!(edit.draft.keymaps[0].application, [""]);
    assert_eq!(edit.draft.keymaps[0].exclude, [""]);

    // Rows and keymaps that are not there.
    edit.remove_app(0, AppList::Exclude, 1);
    edit.remove_app(9, AppList::Exclude, 0);
    edit.add_app(9, AppList::Apps);
    assert_eq!(edit.draft.keymaps[0].exclude, [""]);
}

#[test]
fn all_applications_replaces_the_list() {
    let mut edit = editing("all-apps");
    edit.target_all_apps(0);
    assert_eq!(edit.draft.keymaps[0].application, ["*"]);
}

#[test]
fn rules_are_added_last_and_removed_by_row() {
    let mut edit = editing("rules");
    edit.add_rule(0);
    edit.remove_rule(0, 0);
    let inputs: Vec<&str> = edit.draft.keymaps[0]
        .rules
        .iter()
        .map(|rule| rule.input.as_str())
        .collect();
    assert_eq!(inputs, ["C-d", ""]);
    edit.remove_rule(0, 2);
    edit.remove_rule(9, 0);
    assert_eq!(edit.draft.keymaps[0].rules.len(), 2);
}

#[test]
fn a_field_whose_row_is_gone_has_no_slot() {
    let mut edit = editing("slots");
    assert_eq!(
        slot(&mut edit.draft, Field::RuleOutput(0, 1)).map(|text| text.as_str()),
        Some("Delete")
    );
    edit.remove_rule(0, 1);
    assert!(slot(&mut edit.draft, Field::RuleOutput(0, 1)).is_none());
    assert!(slot(&mut edit.draft, Field::Name(3)).is_none());
}

#[test]
fn a_capture_waits_then_adds_the_app_once() {
    let mut edit = editing("capture");
    let pressed = Instant::now();
    let later = pressed + Duration::from_secs(4);
    edit.start_capture(1, AppList::Apps, pressed);
    assert!(!edit.finish_capture(pressed, || panic!("asked before the countdown ended")));
    assert!(edit.capture.is_some());

    assert!(edit.finish_capture(later, || "notepad.exe".to_owned()));
    assert!(edit.capture.is_none());
    assert_eq!(edit.draft.keymaps[1].application, ["b.exe", "notepad.exe"]);

    // Exe names are matched case-insensitively everywhere, so this is the
    // same app; and a window that denies the query has no name to add.
    for exe in ["NOTEPAD.EXE", ""] {
        edit.start_capture(1, AppList::Apps, pressed);
        assert!(edit.finish_capture(later, || exe.to_owned()));
    }
    assert_eq!(edit.draft.keymaps[1].application, ["b.exe", "notepad.exe"]);
}

#[test]
fn saving_an_untouched_draft_leaves_the_file_as_it_was() {
    let file = TempConfig::new("save-untouched", THREE);
    assert!(file.edit().write(&file.0, false, &Layout::empty()));
    assert_eq!(file.text(), THREE);
}

#[test]
fn saving_writes_the_edit_and_keeps_the_rest() {
    let file = TempConfig::new("save-edit", THREE);
    let mut edit = file.edit();
    *slot(&mut edit.draft, Field::RuleOutput(0, 1)).unwrap() = "End".to_owned();
    assert!(edit.write(&file.0, false, &Layout::empty()));
    assert_eq!(file.text(), THREE.replace("\"Delete\"", "\"End\""));
}

#[test]
fn an_outside_edit_stops_the_save_until_it_is_forced() {
    let file = TempConfig::new("save-outside", THREE);
    let mut edit = file.edit();
    let outside = format!("{THREE}# written by another editor\n");
    std::fs::write(&file.0, &outside).unwrap();

    assert!(!edit.write(&file.0, false, &Layout::empty()));
    assert_eq!(edit.notice, Some(Notice::ExternalChange));
    assert_eq!(file.text(), outside);

    assert!(edit.write(&file.0, true, &Layout::empty()));
    assert_eq!(edit.notice, None);
}

#[test]
fn a_draft_that_would_not_load_is_not_written() {
    let file = TempConfig::new("save-invalid", THREE);
    let mut edit = file.edit();
    *slot(&mut edit.draft, Field::RuleOutput(0, 1)).unwrap() = "Nonsense".to_owned();
    assert!(!edit.write(&file.0, false, &Layout::empty()));
    assert_eq!(edit.issues.len(), 1);
    assert_eq!(edit.notice, None);
    assert_eq!(file.text(), THREE);
    assert!(edit.is_dirty());

    // Corrected: the old complaint goes with it.
    *slot(&mut edit.draft, Field::RuleOutput(0, 1)).unwrap() = "End".to_owned();
    assert!(edit.write(&file.0, false, &Layout::empty()));
    assert!(edit.issues.is_empty());
}

#[test]
fn a_file_that_cannot_be_read_is_reported() {
    let file = TempConfig::new("save-missing", THREE);
    let mut edit = file.edit();
    std::fs::remove_file(&file.0).unwrap();
    assert!(!edit.write(&file.0, false, &Layout::empty()));
    assert!(matches!(edit.notice, Some(Notice::SaveFailed(_))));
}

/// The countdown leaves three seconds in which the list can be rearranged.
#[test]
fn a_capture_follows_its_keymap() {
    let pressed = Instant::now();
    let later = pressed + Duration::from_secs(4);
    let mut selection = Selection::Keymap(0);
    let app = || "notepad.exe".to_owned();

    // Moved itself, moved by a neighbour, and shifted by a deletion above.
    let mut edit = editing("capture-moves");
    edit.start_capture(0, AppList::Apps, pressed);
    edit.move_keymap_down(0, &mut selection); // b a c
    edit.move_keymap_up(1, &mut selection); // a b c
    edit.move_keymap_down(0, &mut selection); // b a c
    edit.remove_keymap(0, &mut selection); // a c
    edit.finish_capture(later, app);
    assert_eq!(edit.draft.keymaps[0].application, ["a.exe", "notepad.exe"]);
    assert_eq!(edit.draft.keymaps[1].application, ["c.exe"]);

    // Deleted: nobody is left to receive the name.
    let mut edit = editing("capture-deleted");
    edit.start_capture(1, AppList::Apps, pressed);
    edit.remove_keymap(1, &mut selection);
    assert!(edit.capture.is_none());
    edit.finish_capture(later, app);
    assert_eq!(edit.draft.keymaps[1].application, ["c.exe"]);
}
