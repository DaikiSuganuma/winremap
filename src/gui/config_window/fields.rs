//! Which value of the draft a control on screen edits.
//!
//! A text box or a slider is named by a [`Field`] or a [`Dial`], and the
//! value behind that name is looked up at the moment it is written: the row a
//! box was made for may be gone by the time its change arrives.

use winremap::config::draft::ConfigDraft;

/// A text value of the draft that has a box on screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::gui) enum Field {
    Name(usize),
    App(usize, usize),
    Exclude(usize, usize),
    RuleInput(usize, usize),
    RuleOutput(usize, usize),
    RecordStart,
    RecordStop,
    RecordPlay,
    Triggers,
    CursorColor,
}

/// A numeric value of the draft that has a slider on screen.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::gui) enum Dial {
    Delay,
    Duration,
    Size,
    Opacity,
}

/// Where a field's text lives in the draft; `None` once its row is gone.
pub(in crate::gui) fn slot(draft: &mut ConfigDraft, field: Field) -> Option<&mut String> {
    match field {
        Field::Name(k) => draft.keymaps.get_mut(k).map(|keymap| &mut keymap.name),
        Field::App(k, i) => draft.keymaps.get_mut(k)?.application.get_mut(i),
        Field::Exclude(k, i) => draft.keymaps.get_mut(k)?.exclude.get_mut(i),
        Field::RuleInput(k, i) => draft
            .keymaps
            .get_mut(k)?
            .rules
            .get_mut(i)
            .map(|rule| &mut rule.input),
        Field::RuleOutput(k, i) => draft
            .keymaps
            .get_mut(k)?
            .rules
            .get_mut(i)
            .map(|rule| &mut rule.output),
        Field::RecordStart => Some(&mut draft.macro_record.start),
        Field::RecordStop => Some(&mut draft.macro_record.stop),
        Field::RecordPlay => Some(&mut draft.macro_record.play),
        Field::Triggers => Some(&mut draft.ime.trigger_keys),
        Field::CursorColor => Some(&mut draft.ime.cursor_color),
    }
}

pub(in crate::gui) fn dial_slot(draft: &mut ConfigDraft, dial: Dial) -> &mut String {
    match dial {
        Dial::Delay => &mut draft.macro_delay,
        Dial::Duration => &mut draft.ime.duration_ms,
        Dial::Size => &mut draft.ime.size,
        Dial::Opacity => &mut draft.ime.opacity,
    }
}
