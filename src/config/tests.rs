mod comments;
mod draft;
mod last_used;

use super::*;
use crate::keymap::tests::us_101;
use crate::keymap::{KeyCombo, Layout, Output, Resolution, parse_key_combo};

/// Every case here compiles against the same reference US keyboard, so a
/// rule's meaning is fixed no matter what is plugged into the machine running
/// the tests. The cases that are *about* the keyboard say which one they mean.
fn parse_str(source: &str) -> Result<RemapTable, ConfigError> {
    super::parse_str(source, &us_101())
}

fn load(path: &Path) -> Result<RemapTable, ConfigError> {
    super::load(path, &us_101())
}

fn combo(spec: &str) -> KeyCombo {
    parse_key_combo(spec, &us_101()).unwrap()
}

fn issues(source: &str) -> Vec<Issue> {
    match parse_str(source) {
        Err(ConfigError::Invalid(issues)) => issues,
        other => panic!("expected Invalid, got {other:?}"),
    }
}

#[test]
fn compiles_valid_config() {
    let table = parse_str(
        r#"
[[keymap]]
name = "global"
application = ["*"]

[keymap.remap]
"CapsLock" = "LCtrl"

[[keymap]]
application = ["phpstorm64.exe"]

[keymap.remap]
"C-h" = "Back"
"#,
    )
    .unwrap();
    assert_eq!(table.keymaps.len(), 2);
    assert_eq!(table.keymaps[0].bare.len(), 1);
    assert_eq!(table.keymaps[1].exact.len(), 1);
    // Anonymous sections get a positional fallback name for diagnostics.
    assert_eq!(table.keymaps[1].name, "keymap #2");
}

#[test]
fn compiles_exclude_macro_and_sequence_rules() {
    let table = parse_str(
        r#"
[[keymap]]
name = "emacs"
application = ["*"]
exclude = ["Zed.exe"]

[keymap.remap]
"C-t" = ["C-Right", "C-Left", "C-S-Right"]
"A-x u" = "C-z"
"#,
    )
    .unwrap();
    let keymap = &table.keymaps[0];
    assert!(matches!(
        keymap.exact.get(&combo("C-t")),
        Some(Output::Seq(seq)) if seq.len() == 3
    ));
    assert_eq!(
        table.resolve("zed.exe", combo("C-t")),
        None,
        "excluded app must not match"
    );
    assert_eq!(
        table.resolve("notepad.exe", combo("A-x")),
        Some(Resolution::Prefix)
    );
    assert_eq!(
        table.resolve_second("notepad.exe", combo("A-x"), combo("u")),
        Some(&Output::Chord(combo("C-z")))
    );
}

#[test]
fn parses_top_level_macro_delay() {
    let table = parse_str("macro_delay_ms = 8\n[[keymap]]\napplication = [\"*\"]\n").unwrap();
    assert_eq!(table.macro_delay_ms, 8);
    // Absent -> burst mode.
    let table = parse_str("[[keymap]]\napplication = [\"*\"]\n").unwrap();
    assert_eq!(table.macro_delay_ms, 0);
}

#[test]
fn rejects_overlong_macro_delay() {
    let found = issues("macro_delay_ms = 99\n[[keymap]]\napplication = [\"*\"]\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("macro_delay_ms"));
    assert_eq!(found[0].line, 1);
}

#[test]
fn ime_indicator_defaults_when_section_absent() {
    let table = parse_str("[[keymap]]\napplication = [\"*\"]\n").unwrap();
    let settings = table.ime_indicator;
    assert!(!settings.enabled, "feature must be opt-in");
    assert_eq!(settings.duration_ms, 800);
    assert_eq!(settings.size, 96);
    assert_eq!(settings.opacity, 200);
}

#[test]
fn parses_full_ime_indicator_section() {
    let table = parse_str(
        "[ime_indicator]\nenabled = true\nduration_ms = 1500\nsize = 128\nopacity = 255\nshow_app_name = true\n\n[[keymap]]\napplication = [\"*\"]\n",
    )
    .unwrap();
    let settings = table.ime_indicator;
    assert!(settings.enabled);
    assert_eq!(settings.duration_ms, 1500);
    assert_eq!(settings.size, 128);
    assert_eq!(settings.opacity, 255);
    assert!(settings.show_app_name);
    // Opt-in: absent means off.
    let table = parse_str("[[keymap]]\napplication = [\"*\"]\n").unwrap();
    assert!(!table.ime_indicator.show_app_name);
}

#[test]
fn partial_ime_indicator_section_keeps_defaults() {
    let table = parse_str("[ime_indicator]\nenabled = true\n\n[[keymap]]\napplication = [\"*\"]\n")
        .unwrap();
    let settings = table.ime_indicator;
    assert!(settings.enabled);
    assert_eq!(settings.duration_ms, 800);
    assert_eq!(settings.size, 96);
    assert_eq!(settings.opacity, 200);
}

#[test]
fn cursor_tint_is_opt_in_and_takes_a_hex_colour() {
    let table = parse_str("[[keymap]]\napplication = [\"*\"]\n").unwrap();
    assert!(
        !table.ime_indicator.change_cursor_color,
        "replacing the session's cursors must never happen unasked (ADR 0067)"
    );
    let table = parse_str(
        "[ime_indicator]\nchange_cursor_color = true\ncursor_color = \"#00a0ff\"\n\n[[keymap]]\napplication = [\"*\"]\n",
    )
    .unwrap();
    assert!(table.ime_indicator.change_cursor_color);
    assert_eq!(table.ime_indicator.cursor_color, (0x00, 0xA0, 0xFF));
    // The panel and the cursor are independent displays of the same state.
    assert!(!table.ime_indicator.enabled);
}

#[test]
fn rejects_a_colour_that_is_not_rrggbb() {
    let found =
        issues("[ime_indicator]\ncursor_color = \"orange\"\n\n[[keymap]]\napplication = [\"*\"]\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("ime_indicator.cursor_color"));
    assert!(found[0].message.contains("#rrggbb"));
    assert_eq!(found[0].line, 2);
}

#[test]
fn rejects_out_of_range_ime_indicator_values() {
    let found = issues(
        "[ime_indicator]\nduration_ms = 50\nsize = 999\nopacity = 300\n\n[[keymap]]\napplication = [\"*\"]\n",
    );
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].message.contains("ime_indicator.duration_ms"));
    assert!(found[0].message.contains("100-5000"));
    assert_eq!(found[0].line, 2);
    assert!(found[1].message.contains("ime_indicator.size"));
    assert_eq!(found[1].line, 3);
    assert!(found[2].message.contains("ime_indicator.opacity"));
    assert_eq!(found[2].line, 4);
}

#[test]
fn parses_ime_indicator_trigger_keys() {
    let table = parse_str(
        "[ime_indicator]\nenabled = true\ntrigger_keys = [\"C-Space\", \"F13\"]\n\n[[keymap]]\napplication = [\"*\"]\n",
    )
    .unwrap();
    assert_eq!(
        table.ime_indicator.trigger_keys,
        vec![combo("C-Space"), combo("F13")]
    );
    // Absent -> empty (built-in VK candidates only).
    let table = parse_str("[[keymap]]\napplication = [\"*\"]\n").unwrap();
    assert!(table.ime_indicator.trigger_keys.is_empty());
}

#[test]
fn rejects_bad_ime_indicator_trigger_keys() {
    let found = issues(
        "[ime_indicator]\ntrigger_keys = [\"C-Bogus\", \"LCtrl\"]\n\n[[keymap]]\napplication = [\"*\"]\n",
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].message.contains("trigger_keys"));
    assert!(found[0].message.contains("Bogus"));
    assert_eq!(found[0].line, 2);
    assert!(found[1].message.contains("cannot be a trigger"));
}

#[test]
fn unknown_ime_indicator_field_is_an_error() {
    let err = parse_str("[ime_indicator]\nenbaled = true\n[[keymap]]\napplication = [\"*\"]\n");
    assert!(err.is_err());
}

#[test]
fn reports_syntax_error_from_toml() {
    let err = parse_str("[[keymap]\n").unwrap_err();
    assert!(matches!(err, ConfigError::Toml(_)));
}

#[test]
fn missing_application_is_an_error() {
    let err = parse_str("[[keymap]]\nname = \"x\"\n").unwrap_err();
    // Reported by serde as a missing field, with toml's span rendering.
    assert!(err.to_string().contains("application"), "{err}");
}

#[test]
fn unknown_field_is_an_error() {
    let err = parse_str("[[keymap]]\napplication = [\"*\"]\napplicatoin = [\"x\"]\n");
    assert!(err.is_err());
}

#[test]
fn reports_bad_key_notation_with_line_numbers() {
    let found = issues(
        "\n[[keymap]]\nname = \"broken\"\napplication = [\"*\"]\n\n[keymap.remap]\n\"C-Bcak\" = \"Back\"\n\"C-h\" = \"Nope\"\n",
    );
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].line, 7);
    assert!(found[0].message.contains("broken"));
    assert!(found[0].message.contains("Bcak"));
    assert_eq!(found[1].line, 8);
    assert!(found[1].message.contains("Nope"));
}

#[test]
fn rejects_wildcard_mixed_with_names() {
    let found = issues("[[keymap]]\napplication = [\"*\", \"notepad.exe\"]\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("wildcard"));
}

#[test]
fn rejects_empty_application_list() {
    let found = issues("[[keymap]]\napplication = []\n");
    assert!(found[0].message.contains("must not be empty"));
}

#[test]
fn rejects_exclude_without_wildcard() {
    let found = issues("[[keymap]]\napplication = [\"notepad.exe\"]\nexclude = [\"zed.exe\"]\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("requires application"));
}

#[test]
fn rejects_modifier_target_on_bare_rule() {
    let found =
        issues("[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"CapsLock\" = \"C-a\"\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("may not have modifiers"));
    assert_eq!(found[0].line, 4);
}

#[test]
fn rejects_macro_target_on_bare_rule() {
    let found = issues(
        "[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"CapsLock\" = [\"a\", \"b\"]\n",
    );
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("may not be a macro"));
}

#[test]
fn rejects_modifier_key_as_input() {
    let found = issues("[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"LCtrl\" = \"a\"\n");
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("cannot be a remap input"));
}

#[test]
fn rejects_plain_and_prefix_conflict() {
    let found = issues(
        "[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"A-x\" = \"F2\"\n\"A-x h\" = \"C-a\"\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let message = &found[0].message;
    assert!(
        message.contains("sequence prefix"),
        "unexpected message: {message}"
    );
}

#[test]
fn rejects_overlong_macro() {
    let found = issues(
        "[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"C-t\" = [\"a\",\"a\",\"a\",\"a\",\"a\",\"a\",\"a\",\"a\",\"a\"]\n",
    );
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("exceeds"));
}

#[test]
fn rejects_rules_that_normalize_to_the_same_combo() {
    let found = issues(
        "[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"C-h\" = \"Back\"\n\"c-H\" = \"Delete\"\n",
    );
    assert_eq!(found.len(), 1);
    assert!(found[0].message.contains("duplicates"));
}

#[test]
fn personal_example_uses_the_macro_table() {
    let source = include_str!("../../examples/personal-ja.toml");
    let table = parse_str(source).expect("example config must be valid");
    assert_eq!(table.macro_delay_ms, 8);
    let comments = crate::config::comments::parse(source, &us_101());
    assert!(comments.general("macro.delay_ms").is_some());
    let first = comments.keymap(0).expect("first keymap");
    // The Adobe entries were commented out on 2026-10-29, so there is no
    // exclude line left to carry a comment — and a commented-out entry must
    // not be mistaken for a live one.
    assert_eq!(first.exclude("photoshop.exe"), None);
    assert!(first.excludes.is_empty(), "{:?}", first.excludes);
}

// ---- macro recording keys (ADR 0043, design doc §4) -----------------------

#[test]
fn omitted_record_stop_defaults_to_the_start_key() {
    let table = parse_str(
        "[macro]\nrecord_start = \"S-F10\"\nrecord_play = \"F10\"\n\n[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"C-h\" = \"Back\"\n",
    )
    .unwrap();
    let keys = table.macro_record.expect("recording should be configured");
    assert_eq!(keys.start, combo("S-F10"));
    // One key toggles: pressing it again is what ends the recording.
    assert_eq!(keys.stop, keys.start);
    assert_eq!(keys.play, combo("F10"));
}

#[test]
fn separate_record_stop_is_kept() {
    let table = parse_str(
        "[macro]\nrecord_start = \"S-F10\"\nrecord_stop = \"S-F11\"\nrecord_play = \"F10\"\n",
    )
    .unwrap();
    let keys = table.macro_record.unwrap();
    assert_eq!(keys.stop, combo("S-F11"));
}

#[test]
fn recording_is_off_when_no_keys_are_configured() {
    let table = parse_str("[macro]\ndelay_ms = 8\n").unwrap();
    assert!(table.macro_record.is_none());
}

#[test]
fn rejects_record_keys_configured_by_halves() {
    let found = issues("[macro]\nrecord_start = \"S-F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("must both be set"));

    // Said together with a mistake elsewhere in the section, not only once
    // that one is out of the way.
    let found = issues("[macro]\ndelay_ms = 99\nrecord_start = \"S-F10\"\n");
    assert_eq!(found.len(), 2);
    assert!(found[1].message.contains("must both be set"));

    let found = issues("[macro]\nrecord_play = \"F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("must both be set"));
}

#[test]
fn rejects_bad_record_key_notation() {
    let found = issues("[macro]\nrecord_start = \"S-Nope\"\nrecord_play = \"F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].message.contains("macro.record_start"),
        "message should name the field: {}",
        found[0].message
    );
    assert_eq!(found[0].line, 2);
}

#[test]
fn rejects_modifier_only_record_key() {
    let found = issues("[macro]\nrecord_start = \"LCtrl\"\nrecord_play = \"F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("modifier key"));
}

#[test]
fn rejects_a_play_key_that_also_records() {
    // One key cannot mean both "end this recording" and "replay it" — the
    // press that ends a recording would immediately replay it.
    let found = issues("[macro]\nrecord_start = \"F10\"\nrecord_play = \"F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("must differ"));

    let found =
        issues("[macro]\nrecord_start = \"S-F10\"\nrecord_stop = \"F10\"\nrecord_play = \"F10\"\n");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("must differ"));
}

#[test]
fn rejects_a_record_key_that_a_keymap_also_remaps() {
    let found = issues(
        "[macro]\nrecord_start = \"S-F10\"\nrecord_play = \"F10\"\n\n[[keymap]]\nname = \"global\"\napplication = [\"*\"]\n[keymap.remap]\n\"S-F10\" = \"Home\"\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    let message = &found[0].message;
    assert!(message.contains("record_start"), "{message}");
    assert!(message.contains("global"), "{message}");
    assert!(message.contains("never fire"), "{message}");
    // Positioned at the [macro] line, which is what the user must change.
    assert_eq!(found[0].line, 2);
}

#[test]
fn a_bare_rule_shadows_every_chord_on_that_key() {
    // `F10 = "Home"` matches on the VK alone, so it would swallow S-F10 too.
    let found = issues(
        "[macro]\nrecord_start = \"S-F10\"\nrecord_play = \"F10\"\n\n[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"F10\" = \"Home\"\n",
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().any(|i| i.message.contains("record_start")));
    assert!(found.iter().any(|i| i.message.contains("record_play")));
}

#[test]
fn a_toggle_key_collision_is_reported_once() {
    // start and stop are the same key here; one rule, one issue.
    let found = issues(
        "[macro]\nrecord_start = \"S-F10\"\nrecord_play = \"F10\"\n\n[[keymap]]\napplication = [\"*\"]\n[keymap.remap]\n\"S-F10\" = \"Home\"\n",
    );
    assert_eq!(found.len(), 1, "{found:?}");
}

/// A scratch path under the OS temp dir. The counter keeps parallel test
/// threads off each other's files without pulling in a temp-file crate.
fn scratch_dir(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("winremap-test-{tag}-{}-{id}", std::process::id()));
    // A previous failed run may have left it behind.
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn the_default_config_is_valid() {
    // What first run writes must load, or WinRemap creates a file and then
    // refuses to start on it. Checked with *no* keyboard: this is the one
    // config the user did not choose, so it may not depend on what they have
    // plugged in — or on the layout having been readable (ADR 0063).
    let table = super::parse_str(DEFAULT_CONFIG, &Layout::empty()).unwrap();
    assert_eq!(table.keymaps.len(), 1);
    assert_eq!(table.keymaps[0].name, "notepad");
}

#[test]
fn default_config_is_embedded_with_lf_endings() {
    // The bytes of this constant are the bytes of every user's first config,
    // and they come from whatever the checkout put on disk at build time. A
    // machine with core.autocrlf=true would embed CRLF and ship a different
    // file than one without — which is what split 0.8.0 (CI wrote 1730 bytes,
    // a local build 1695). .gitattributes pins the endings; this fails the
    // build if that pin ever stops holding, because nothing else would show it.
    assert!(
        !DEFAULT_CONFIG.contains('\r'),
        "DEFAULT_CONFIG carries CR — the checkout converted line endings, \
         so this build would write a different config than a LF one"
    );
}

#[test]
fn create_default_writes_a_loadable_config() {
    // %APPDATA%\winremap does not exist on a first run either.
    let dir = scratch_dir("create");
    let path = dir.join("winremap").join("config.toml");

    create_default(&path).unwrap();

    assert_eq!(std::fs::read_to_string(&path).unwrap(), DEFAULT_CONFIG);
    load(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn create_default_refuses_to_overwrite() {
    let dir = scratch_dir("overwrite");
    let path = dir.join("config.toml");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "# mine\n").unwrap();

    let err = create_default(&path).unwrap_err();

    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
    // The user's file is untouched.
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine\n");
    std::fs::remove_dir_all(&dir).unwrap();
}
