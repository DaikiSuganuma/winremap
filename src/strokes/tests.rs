//! The streams the sender emits, spelled out key by key.
//!
//! Applications sample modifier state while these arrive, so the *order* is
//! the behaviour: a mask after the Alt release, or a modifier pressed after
//! its key, would type-check and still open a menu or lose a shortcut.

use super::*;
use crate::keymap::Mods;

const LSHIFT: u16 = 0xA0;
const LCTRL: u16 = 0xA2;
const RCTRL: u16 = 0xA3;
const LALT: u16 = 0xA4;
const LWIN: u16 = 0x5B;
const MASK: u16 = VK_MENU_MASK;
const LEFT: u16 = 0x25;
const RIGHT: u16 = 0x27;
const BACK: u16 = 0x08;

const HELD_LSHIFT: SideMods = 1;
const HELD_LCTRL: SideMods = 1 << 2;
const HELD_RCTRL: SideMods = 1 << 3;
const HELD_LALT: SideMods = 1 << 4;
const ALL_HELD: SideMods = 0xFF;

impl<const N: usize> Strokes<N> {
    /// `v` / `^` for down and up, the key, and whether it is remap output
    /// rather than compensation.
    fn stream(&self) -> Vec<(char, u16, bool)> {
        self.as_slice()
            .iter()
            .map(|stroke| {
                let direction = if stroke.up { '^' } else { 'v' };
                (direction, stroke.vk, stroke.mark == Mark::Remap)
            })
            .collect()
    }
}

fn combo(mods: Mods, vk: u16) -> KeyCombo {
    KeyCombo { mods, vk }
}

fn macro_stream(sequence: &[KeyCombo], held: SideMods) -> Vec<(char, u16, bool)> {
    let mut strokes = Strokes::<MACRO_STROKES>::default();
    let mut current = held;
    for combo in sequence {
        current = push_tap(&mut strokes, current, *combo);
    }
    push_restore(&mut strokes, current, held);
    strokes.stream()
}

#[test]
fn an_exact_press_lifts_the_modifier_it_does_not_want() {
    // C-h = "Back" with the left Ctrl held.
    let adjustment = crate::keymap::sides::exact_adjustment(Mods::NONE, HELD_LCTRL);
    let target = combo(Mods::NONE, BACK);
    assert_eq!(
        exact_down(target, adjustment).stream(),
        [('^', LCTRL, false), ('v', BACK, true)]
    );
    assert_eq!(
        exact_up(target, adjustment, HELD_LCTRL).stream(),
        [('^', BACK, true), ('v', LCTRL, false)]
    );
}

#[test]
fn a_modifier_released_meanwhile_is_not_pressed_again() {
    let adjustment = crate::keymap::sides::exact_adjustment(Mods::NONE, HELD_LCTRL);
    assert_eq!(
        exact_up(combo(Mods::NONE, BACK), adjustment, 0).stream(),
        [('^', BACK, true)]
    );
}

#[test]
fn an_exact_press_masks_a_lifted_alt_before_releasing_it() {
    let adjustment = crate::keymap::sides::exact_adjustment(Mods::CTRL, HELD_LALT);
    let target = combo(Mods::CTRL, LEFT);
    assert_eq!(
        exact_down(target, adjustment).stream(),
        [
            ('v', MASK, false),
            ('^', MASK, false),
            ('^', LALT, false),
            ('v', LCTRL, false),
            ('v', LEFT, true),
        ]
    );
    assert_eq!(
        exact_up(target, adjustment, HELD_LALT).stream(),
        [('^', LEFT, true), ('^', LCTRL, false), ('v', LALT, false),]
    );
}

#[test]
fn a_consumed_alt_is_released_behind_a_mask() {
    // The release itself is remap output: the hook's modifier tracking has to
    // follow it (ADR 0015).
    assert_eq!(
        masked_modifier_up(LALT).stream(),
        [('v', MASK, false), ('^', MASK, false), ('^', LALT, true)]
    );
}

#[test]
fn a_macro_moves_modifiers_by_difference() {
    // C-Right, C-Left, C-S-Right with Ctrl held never touches Ctrl (ADR 0017).
    let both = Mods::CTRL.with(Mods::SHIFT);
    assert_eq!(
        macro_stream(
            &[
                combo(Mods::CTRL, RIGHT),
                combo(Mods::CTRL, LEFT),
                combo(both, RIGHT),
            ],
            HELD_RCTRL,
        ),
        [
            ('v', RIGHT, true),
            ('^', RIGHT, true),
            ('v', LEFT, true),
            ('^', LEFT, true),
            ('v', LSHIFT, false),
            ('v', RIGHT, true),
            ('^', RIGHT, true),
            ('^', LSHIFT, false),
        ]
    );
}

#[test]
fn a_macro_puts_back_what_it_lifted() {
    assert_eq!(
        macro_stream(&[combo(Mods::NONE, BACK)], HELD_LSHIFT | HELD_RCTRL),
        [
            ('^', LSHIFT, false),
            ('^', RCTRL, false),
            ('v', BACK, true),
            ('^', BACK, true),
            ('v', LSHIFT, false),
            ('v', RCTRL, false),
        ]
    );
}

#[test]
fn a_macro_masks_every_alt_and_win_it_releases() {
    assert_eq!(
        macro_stream(&[combo(Mods::WIN, LEFT)], HELD_LALT),
        [
            ('v', MASK, false),
            ('^', MASK, false),
            ('^', LALT, false),
            ('v', LWIN, false),
            ('v', LEFT, true),
            ('^', LEFT, true),
            ('v', MASK, false),
            ('^', MASK, false),
            ('^', LWIN, false),
            ('v', LALT, false),
        ]
    );
}

/// `Strokes::push` drops what does not fit, which would leave a modifier stuck
/// down; the sizes have to cover the worst input there is.
#[test]
fn the_longest_streams_fit_their_lists() {
    let all = Mods::CTRL.with(Mods::ALT).with(Mods::SHIFT).with(Mods::WIN);
    // Alternating between nothing and everything is the most a transition can
    // be asked for: every side released, then every class pressed.
    let worst: Vec<KeyCombo> = (0..MAX_RECORDED_LEN)
        .map(|i| combo(if i % 2 == 0 { Mods::NONE } else { all }, BACK))
        .collect();

    let mut config = Strokes::<MACRO_STROKES>::default();
    let mut current = ALL_HELD;
    for combo in &worst[..MAX_MACRO_LEN] {
        current = push_tap(&mut config, current, *combo);
    }
    push_restore(&mut config, current, ALL_HELD);
    assert!(config.len < MACRO_STROKES);

    let mut recorded = Strokes::<RECORDED_STROKES>::default();
    let mut current = ALL_HELD;
    for combo in &worst {
        current = push_tap(&mut recorded, current, *combo);
    }
    push_restore(&mut recorded, current, ALL_HELD);
    assert!(recorded.len < RECORDED_STROKES);

    let adjustment = crate::keymap::sides::exact_adjustment(Mods::NONE, ALL_HELD);
    assert!(exact_down(combo(Mods::NONE, BACK), adjustment).len < CHORD_STROKES);
}
