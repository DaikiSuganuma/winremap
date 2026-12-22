//! What the read-only panes say: a keymap's rules and the general settings
//! as the live table has them, one row of strings at a time. How a row is
//! drawn is the drawing layer's (ADR 0093).

use std::collections::{HashMap, HashSet};

use super::labels::keymap_label;
use crate::i18n;
use winremap::config::comments::ConfigComments;
use winremap::ime_indicator_settings::IndicatorSettings;
use winremap::keymap::{
    KeyCombo, Keymap, Output, RemapTable, combo_notation, key_name, vk_display_name,
};

/// Every rule of one keymap as (input, output) display strings, sorted.
///
/// The maps iterate in arbitrary order, so the sort is what keeps the table
/// from reshuffling between drawings. Sharing this with the duplicate scan is
/// what makes the two agree on what "the same input" means.
pub(in crate::gui) fn rule_rows(keymap: &Keymap) -> Vec<(String, String)> {
    // The keyboard's own spelling, so this table, the comments keyed off it,
    // and the file all say `C-;` for the same rule (ADR 0063).
    let layout = crate::layout::current();
    let notation = |combo: &KeyCombo| combo_notation(combo, &layout);
    let key = |vk: u16| key_name(vk, &layout).unwrap_or_else(|| vk_display_name(vk));
    let mut rules: Vec<(String, String)> = Vec::new();
    for (input, output) in &keymap.exact {
        rules.push((notation(input), render_output(output)));
    }
    for (input_vk, output_vk) in &keymap.bare {
        rules.push((key(*input_vk), key(*output_vk)));
    }
    for (first, seconds) in &keymap.seqs {
        for (second, output) in seconds {
            rules.push((
                format!("{} {}", notation(first), notation(second)),
                render_output(output),
            ));
        }
    }
    rules.sort();
    rules
}

/// Which *other* keymaps bind each input, keyed by the input as displayed.
///
/// A key bound in two keymaps is the thing that is impossible to see in a
/// long config file and surprising at the keyboard: only one of them can win
/// (ADR 0004), and which one is not obvious from reading either in isolation.
pub(in crate::gui) fn shared_inputs(
    table: &RemapTable,
    index: usize,
) -> HashMap<String, Vec<String>> {
    let mut owners: HashMap<String, Vec<String>> = HashMap::new();
    let Some(mine) = table.keymaps.get(index) else {
        return owners;
    };
    // Only the inputs this keymap displays can fill a cell, so the scan drops
    // everything else instead of carrying the whole config around.
    let mine: HashSet<String> = rule_rows(mine)
        .into_iter()
        .map(|(input, _)| input)
        .collect();
    for (other, keymap) in table.keymaps.iter().enumerate() {
        if other == index {
            continue;
        }
        for (input, _) in rule_rows(keymap) {
            if !mine.contains(&input) {
                continue;
            }
            owners.entry(input).or_default().push(keymap_label(keymap));
        }
    }
    owners
}

/// The note under a rule list that has a macro in it; `None` for one that
/// has none.
pub(in crate::gui) fn macro_note_text(keymap: &Keymap) -> Option<String> {
    let has_macro = keymap
        .exact
        .values()
        .chain(keymap.seqs.values().flat_map(|seconds| seconds.values()))
        .any(|output| matches!(output, Output::Seq(_)));
    if !has_macro {
        return None;
    }
    let delay = crate::hook::REMAP_TABLE
        .load()
        .as_ref()
        .map_or(0, |table| table.macro_delay_ms);
    Some(i18n::macro_note(delay))
}

/// A macro is a sequence, so it reads as one: arrows say "then", where the
/// commas the file uses only said "and".
fn render_output(output: &Output) -> String {
    match output {
        Output::Chord(combo) => combo.to_string(),
        Output::Seq(combos) => combos
            .iter()
            .map(|combo| combo.to_string())
            .collect::<Vec<_>>()
            .join(" → "),
    }
}

/// One row of a settings section: what it is, the key in the file, the value
/// in effect, and the user's own note.
pub(in crate::gui) type SettingRow<'a> = (&'a str, &'a str, String, Option<&'a str>);

/// The rows of the `[macro]` section.
pub(in crate::gui) fn macro_rows<'a>(
    table: &RemapTable,
    comments: &'a ConfigComments,
) -> Vec<SettingRow<'a>> {
    let texts = i18n::t();
    // The v0.1 spelling still works, so show whichever key the file uses
    // (ADR 0039) - otherwise the comment column would come up empty.
    let (delay_key, delay_comment) = match comments.general("macro.delay_ms") {
        Some(comment) => ("delay_ms", Some(comment)),
        None => match comments.general("macro_delay_ms") {
            Some(comment) => ("macro_delay_ms", Some(comment)),
            None => ("delay_ms", None),
        },
    };
    let mut rows: Vec<SettingRow<'a>> = vec![(
        texts.config_macro_delay,
        delay_key,
        table.macro_delay_ms.to_string(),
        delay_comment,
    )];
    // Recording is opt-in, so the three keys only earn rows once they exist
    // (ADR 0043); listing "(not configured)" three times would be noise for
    // everyone who does not use the feature.
    if let Some(keys) = table.macro_record.as_ref() {
        rows.push((
            texts.config_macro_record_start,
            "record_start",
            keys.start.to_string(),
            comments.general("macro.record_start"),
        ));
        rows.push((
            texts.config_macro_record_stop,
            "record_stop",
            keys.stop.to_string(),
            comments.general("macro.record_stop"),
        ));
        rows.push((
            texts.config_macro_record_play,
            "record_play",
            keys.play.to_string(),
            comments.general("macro.record_play"),
        ));
    }
    rows
}

/// The macro held in memory, as one line; "(none)" when there is none.
pub(in crate::gui) fn recorded_macro_text() -> String {
    match crate::macro_record::recorded() {
        Some(ref commands) if !commands.is_empty() => commands
            .iter()
            .map(|combo| combo.to_string())
            .collect::<Vec<_>>()
            .join(" → "),
        _ => i18n::t().config_none.to_owned(),
    }
}

/// The rows of the `[ime_indicator]` section.
pub(in crate::gui) fn ime_rows<'a>(
    settings: &IndicatorSettings,
    comments: &'a ConfigComments,
) -> Vec<SettingRow<'a>> {
    let texts = i18n::t();
    let triggers = if settings.trigger_keys.is_empty() {
        texts.config_none.to_owned()
    } else {
        settings
            .trigger_keys
            .iter()
            .map(|combo| combo.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };

    let mut rows: Vec<(&str, &str, String)> = vec![(
        texts.config_ime_enabled,
        "enabled",
        on_off(settings.enabled),
    )];
    // The rest only describe how the panel looks, which is noise while the
    // feature is off.
    if settings.enabled {
        rows.extend([
            (
                texts.config_ime_duration,
                "duration_ms",
                settings.duration_ms.to_string(),
            ),
            (texts.config_ime_size, "size", settings.size.to_string()),
            (
                texts.config_ime_opacity,
                "opacity",
                settings.opacity.to_string(),
            ),
            (
                texts.config_ime_show_app_name,
                "show_app_name",
                on_off(settings.show_app_name),
            ),
            (texts.config_ime_triggers, "trigger_keys", triggers),
        ]);
    }

    // Outside the `enabled` block on purpose. The tint is independent of the
    // panel (ADR 0067) — it works with `enabled = false`, and acceptance M-6
    // is the item that checks exactly that. Folding it in with the panel's
    // appearance would tell the reader it needs the panel switched on.
    rows.push((
        texts.config_ime_change_cursor_color,
        "change_cursor_color",
        on_off(settings.change_cursor_color),
    ));
    if settings.change_cursor_color {
        let (r, g, b) = settings.cursor_color;
        rows.push((
            texts.config_ime_cursor_color,
            "cursor_color",
            // The spelling the config accepts, so what is shown can be typed
            // back in (`parse_hex_color` takes `#rrggbb` and nothing else).
            format!("#{r:02x}{g:02x}{b:02x}"),
        ));
    }

    rows.into_iter()
        .map(|(label, key, value)| {
            let comment = comments.general(&format!("ime_indicator.{key}"));
            (label, key, value, comment)
        })
        .collect()
}

fn on_off(value: bool) -> String {
    let texts = i18n::t();
    if value {
        texts.config_on
    } else {
        texts.config_off
    }
    .to_owned()
}
