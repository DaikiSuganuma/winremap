//! Replaying a recorded macro while the user may still be typing (ADR 0099).
//!
//! With `delay_ms` set a replay goes out one command at a time, and real
//! modifier keys can arrive in between. So nothing is remembered from one
//! command to the next: what is down is asked each time.

use super::{RECORDED_STROKES, Strokes, push_restore, push_tap};
use crate::keymap::KeyCombo;
use crate::keymap::sides::SideMods;

/// What a replay needs from the keyboard. A trait so that the tests can press
/// keys at the worst moments.
pub trait Keyboard {
    /// The modifiers applications currently see as down, ours included.
    fn visible(&self) -> SideMods;
    /// The modifiers the user is holding, whatever we did to them.
    fn held(&self) -> SideMods;
    /// Sends the strokes with nothing in between them.
    fn send<const N: usize>(&mut self, strokes: &Strokes<N>);
    fn pause(&mut self);
}

/// Taps each command once, in order. `paced` pauses after every one;
/// otherwise they all go out together, and nothing can interleave.
pub fn replay(commands: &[KeyCombo], paced: bool, keyboard: &mut impl Keyboard) {
    let mut strokes = Strokes::<RECORDED_STROKES>::default();
    let mut current = keyboard.visible();
    for combo in commands {
        current = push_tap(&mut strokes, current, *combo);
        if paced {
            keyboard.send(&strokes);
            strokes.clear();
            keyboard.pause();
            current = keyboard.visible();
        }
    }
    let held = keyboard.held();
    push_restore(&mut strokes, current, held);
    keyboard.send(&strokes);

    // A key let go between that question and the send was pressed again after
    // its release, and nothing else would ever let it up.
    let released = held & !keyboard.held();
    if released != 0 {
        strokes.clear();
        push_restore(&mut strokes, released, 0);
        keyboard.send(&strokes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Mods;
    use crate::keymap::sides::{side_bit, side_mods_to_mods};

    const LSHIFT: SideMods = 1;
    const LCTRL: SideMods = 1 << 2;
    const LALT: SideMods = 1 << 4;
    const A: u16 = 0x41;

    /// A user's hand on the keyboard: what is held changes at the given
    /// pause, or just before the given send.
    #[derive(Default)]
    struct Desk {
        visible: SideMods,
        held: SideMods,
        at_pause: Vec<(usize, SideMods)>,
        before_send: Vec<(usize, SideMods)>,
        pauses: usize,
        sends: usize,
        /// Each key pressed, with the modifiers applications saw under it.
        typed: Vec<(Mods, u16)>,
    }

    impl Desk {
        fn holding(held: SideMods) -> Self {
            Self {
                visible: held,
                held,
                ..Self::default()
            }
        }

        fn hand(&mut self, now: SideMods) {
            self.visible = (self.visible & !(self.held & !now)) | (now & !self.held);
            self.held = now;
        }
    }

    fn due(script: &[(usize, SideMods)], step: usize) -> Option<SideMods> {
        script
            .iter()
            .find(|(at, _)| *at == step)
            .map(|(_, now)| *now)
    }

    impl Keyboard for Desk {
        fn visible(&self) -> SideMods {
            self.visible
        }

        fn held(&self) -> SideMods {
            self.held
        }

        fn send<const N: usize>(&mut self, strokes: &Strokes<N>) {
            if let Some(now) = due(&self.before_send, self.sends) {
                self.hand(now);
            }
            self.sends += 1;
            for stroke in strokes.as_slice() {
                match side_bit(stroke.vk) {
                    Some(bit) if stroke.up => self.visible &= !bit,
                    Some(bit) => self.visible |= bit,
                    None if stroke.vk == A && !stroke.up => {
                        self.typed
                            .push((side_mods_to_mods(self.visible), stroke.vk));
                    }
                    None => {}
                }
            }
        }

        fn pause(&mut self) {
            if let Some(now) = due(&self.at_pause, self.pauses) {
                self.hand(now);
            }
            self.pauses += 1;
        }
    }

    fn commands(mods: &[Mods]) -> Vec<KeyCombo> {
        mods.iter().map(|&mods| KeyCombo { mods, vk: A }).collect()
    }

    /// Replays and checks that every command arrived as recorded, and that
    /// the modifiers end up where the user's hand is.
    fn check(mut desk: Desk, mods: &[Mods], paced: bool) {
        replay(&commands(mods), paced, &mut desk);
        let typed: Vec<Mods> = desk.typed.iter().map(|(mods, _)| *mods).collect();
        assert_eq!(typed, mods);
        assert_eq!(desk.visible, desk.held, "a modifier was left wrong");
    }

    const PLAIN: [Mods; 3] = [Mods::NONE; 3];

    #[test]
    fn a_modifier_pressed_midway_does_not_join_the_commands() {
        // The known issue of 2.0.0: a recorded `a` arriving as Ctrl+A.
        for pressed in [LCTRL, LSHIFT, LALT] {
            let desk = Desk {
                at_pause: vec![(0, pressed)],
                ..Desk::default()
            };
            check(desk, &PLAIN, true);
        }
    }

    #[test]
    fn a_modifier_released_midway_does_not_stay_down() {
        let desk = Desk {
            at_pause: vec![(1, 0)],
            ..Desk::holding(LCTRL)
        };
        check(desk, &PLAIN, true);
    }

    #[test]
    fn a_modifier_the_macro_needs_survives_the_user_letting_go_of_it() {
        let desk = Desk {
            at_pause: vec![(0, LCTRL), (1, 0)],
            ..Desk::default()
        };
        check(desk, &[Mods::CTRL; 4], true);
    }

    #[test]
    fn a_release_during_the_last_send_is_noticed() {
        // Three commands, then the restore: the hand lifts between deciding
        // to press the modifier again and the press going out.
        let desk = Desk {
            before_send: vec![(3, 0)],
            ..Desk::holding(LCTRL)
        };
        check(desk, &PLAIN, true);
        let desk = Desk {
            before_send: vec![(0, 0)],
            ..Desk::holding(LCTRL)
        };
        check(desk, &PLAIN, false);
    }

    #[test]
    fn an_undisturbed_replay_puts_the_modifiers_back() {
        for paced in [false, true] {
            let mods = [Mods::NONE, Mods::CTRL, Mods::ALT.with(Mods::SHIFT)];
            check(Desk::holding(LCTRL | LALT), &mods, paced);
            check(Desk::default(), &mods, paced);
        }
    }
}
