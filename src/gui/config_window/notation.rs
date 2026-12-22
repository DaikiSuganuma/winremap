//! The line under a key-notation box in edit mode (v0.4 screen design §6):
//! the reading of a valid value, the reason for an invalid one. Parsed by
//! the parser the config is compiled with, so a box is marked for exactly
//! the values a save would reject.

use crate::i18n;
use winremap::keymap::{
    KeyCombo, KeyParseError, parse_input_pattern, parse_key_combo, suggest_key_name,
};

/// What a key-notation field's feedback line says (screen design §6.1–6.2):
/// the reading of a valid value, the reason for an invalid one.
pub(in crate::gui) enum NotationCheck {
    Valid(String),
    Invalid(String),
}

/// Which notation a field holds, and so how it is parsed and read back.
#[derive(Clone, Copy)]
pub(in crate::gui) enum Notation {
    /// A rule input: a chord or a two-stroke sequence.
    Input,
    /// A rule output: a chord, or a comma-separated macro.
    Output,
    /// A single chord (the recording keys).
    Chord,
    /// Comma-separated chords (the IME trigger keys).
    ChordList,
}

pub(in crate::gui) fn check_notation(kind: Notation, text: &str) -> Option<NotationCheck> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        // A row still being typed; the save-time validation still gates.
        return None;
    }
    // The same keyboard the config is compiled against, so the box turns red
    // for exactly the rules a save would reject (ADR 0063).
    let layout = crate::layout::current();
    let rendered = match kind {
        Notation::Input => {
            parse_input_pattern(trimmed, &layout).map(|pattern| i18n::input_human(&pattern))
        }
        Notation::Chord => parse_key_combo(trimmed, &layout).map(|combo| i18n::combo_human(&combo)),
        Notation::Output => parse_combo_list(trimmed).map(|combos| i18n::output_human(&combos)),
        Notation::ChordList => parse_combo_list(trimmed).map(|combos| {
            combos
                .iter()
                .map(i18n::combo_human)
                .collect::<Vec<_>>()
                .join(" / ")
        }),
    };
    Some(match rendered {
        Ok(reading) => NotationCheck::Valid(reading),
        Err(error) => NotationCheck::Invalid(notation_error_text(&error)),
    })
}

fn parse_combo_list(text: &str) -> Result<Vec<KeyCombo>, KeyParseError> {
    let layout = crate::layout::current();
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| parse_key_combo(part, &layout))
        .collect()
}

/// The reason line under an invalid field: the parser's technical English,
/// except an unknown key name with a near miss, which earns the friendlier
/// "did you mean" (screen design §6.2).
fn notation_error_text(error: &KeyParseError) -> String {
    if let KeyParseError::UnknownKey(name) = error
        && let Some(suggest) = suggest_key_name(name)
    {
        return i18n::unknown_key_suggestion(name, suggest);
    }
    error.to_string()
}
