//! Which keys the sender presses and releases, and in what order: the
//! substitute key, the held modifiers lifted out of its way, and the menu
//! mask (config-spec §3.1, ADR 0005, ADR 0098).
//!
//! Applications sample modifier state while these arrive, so the order *is*
//! the behaviour. Deciding it here, away from `SendInput`, is what lets the
//! tests spell every stream out key by key; the binary's `sender` turns each
//! [`Stroke`] into an `INPUT` and sends the list as it stands.
//!
//! Runs inside the keyboard hook callback, so everything is a fixed-size
//! array on the stack — no allocation, no locking (AGENTS.md invariant 2).

pub mod replay;
#[cfg(test)]
mod tests;

use crate::keymap::sides::{
    ALT_WIN_SIDES, ModAdjustment, SIDE_VKS, SideMods, class_left_vks, plan_transition,
};
use crate::keymap::{KeyCombo, MAX_MACRO_LEN};
use crate::recorder::MAX_RECORDED_LEN;

/// What a stroke is for, which decides whether the hook's own modifier
/// tracking follows it when it comes back around (ADR 0006).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    /// Remap output: the substitute key, or a modifier acting as one.
    #[default]
    Remap,
    /// A transient lift or restore. It changes what applications see, not
    /// which chord is logically held.
    Compensation,
}

/// One key going down or up.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Stroke {
    pub vk: u16,
    pub up: bool,
    pub mark: Mark,
}

/// Reserved VK used as a "menu mask": tapping it between an Alt/Win down and
/// up breaks the lone-tap pattern Windows uses to trigger the menu bar and
/// Start menu, while applications ignore the key itself (ADR 0015; same
/// technique as Keyhac/AutoHotkey).
const VK_MENU_MASK: u16 = 0xFF;

/// A chord is at most: 8 side releases + 4 added presses + 1 key.
pub const CHORD_STROKES: usize = 16;
/// A macro: worst-case per element is a full modifier transition (mask 2 +
/// 8 releases + 4 presses) plus the key tap, and the final restore is another
/// full transition.
pub const MACRO_STROKES: usize = MAX_MACRO_LEN * 16 + 16;
/// Same worst case for a recorded macro, which holds more commands
/// (ADR 0043). Sized separately because this list only ever lives on the
/// macro-record thread's stack, never inside the hook callback (ADR 0044).
pub const RECORDED_STROKES: usize = MAX_RECORDED_LEN * 16 + 16;

/// Strokes in the order they must arrive, up to `N` of them.
pub struct Strokes<const N: usize> {
    strokes: [Stroke; N],
    len: usize,
}

impl<const N: usize> Default for Strokes<N> {
    fn default() -> Self {
        Self {
            strokes: [Stroke::default(); N],
            len: 0,
        }
    }
}

impl<const N: usize> Strokes<N> {
    pub fn as_slice(&self) -> &[Stroke] {
        &self.strokes[..self.len]
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }

    fn push(&mut self, vk: u16, up: bool, mark: Mark) {
        // Silently dropping would corrupt modifier state; the bound is a
        // static property of the sequences built below, so overflow is a
        // programming error caught in tests, not a runtime condition.
        debug_assert!(self.len < N);
        if self.len < N {
            self.strokes[self.len] = Stroke { vk, up, mark };
            self.len += 1;
        }
    }
}

/// The press of an exact-rule target: lifts the held modifiers the chord
/// does not want, presses the ones it needs, then the target key (ADR 0005).
/// `adjustment` is what the engine decided for this press
/// ([`crate::keymap::sides::exact_adjustment`]) and will undo on release.
pub fn exact_down(target: KeyCombo, adjustment: ModAdjustment) -> Strokes<CHORD_STROKES> {
    let mut strokes = Strokes::default();

    // The original chord key was suppressed, so without a mask the injected
    // Alt/Win up would read as a lone tap and pop the menu / Start menu.
    if adjustment.lifted & ALT_WIN_SIDES != 0 {
        push_menu_mask(&mut strokes);
    }
    for (i, &vk) in SIDE_VKS.iter().enumerate() {
        if adjustment.lifted & (1 << i) != 0 {
            strokes.push(vk, true, Mark::Compensation);
        }
    }
    for vk in class_left_vks(adjustment.added) {
        strokes.push(vk, false, Mark::Compensation);
    }
    strokes.push(target.vk, false, Mark::Remap);
    strokes
}

/// The release of an exact-rule target, restoring the modifier state to match
/// what is still physically held (`still_held`, which the user may have
/// changed while the remapped key was down).
pub fn exact_up(
    target: KeyCombo,
    adjustment: ModAdjustment,
    still_held: SideMods,
) -> Strokes<CHORD_STROKES> {
    let mut strokes = Strokes::default();
    strokes.push(target.vk, true, Mark::Remap);
    for vk in class_left_vks(adjustment.added) {
        strokes.push(vk, true, Mark::Compensation);
    }
    for (i, &vk) in SIDE_VKS.iter().enumerate() {
        // Only restore keys the user is still holding; re-pressing a
        // modifier they already released would wedge it down.
        if adjustment.lifted & (1 << i) != 0 && still_held & (1 << i) != 0 {
            strokes.push(vk, false, Mark::Compensation);
        }
    }
    strokes
}

/// `[mask, up]` for a physical Alt/Win key-up whose chord we consumed: the
/// mask tap must land *before* the up event. The up is remap output so the
/// hook's modifier tracking follows it (ADR 0015).
pub fn masked_modifier_up(vk: u16) -> Strokes<CHORD_STROKES> {
    let mut strokes = Strokes::default();
    push_menu_mask(&mut strokes);
    strokes.push(vk, true, Mark::Remap);
    strokes
}

/// One key and nothing else: a bare-key rule's output (config-spec §3.2), or
/// the auto-repeat of a target whose modifiers were adjusted at its press.
pub fn key_only(vk: u16, up: bool) -> Strokes<CHORD_STROKES> {
    let mut strokes = Strokes::default();
    strokes.push(vk, up, Mark::Remap);
    strokes
}

/// One command of a macro: the modifiers it needs, then the key down and up.
/// Returns the side state it leaves behind.
pub fn push_tap<const N: usize>(
    strokes: &mut Strokes<N>,
    current: SideMods,
    combo: KeyCombo,
) -> SideMods {
    let (release, press) = plan_transition(current, combo.mods);
    let current = transition_mods(strokes, current, release, press);
    strokes.push(combo.vk, false, Mark::Remap);
    strokes.push(combo.vk, true, Mark::Remap);
    current
}

/// Restores the physically held state after a macro: drop synthesized sides,
/// re-press held ones we released along the way.
pub fn push_restore<const N: usize>(strokes: &mut Strokes<N>, current: SideMods, held: SideMods) {
    transition_mods(strokes, current, current & !held, held & !current);
}

/// Writes the planned transition and returns the new side state. Releases
/// come first (masked when they involve Alt/Win) so a chord never gains
/// extra modifiers mid-flight.
fn transition_mods<const N: usize>(
    strokes: &mut Strokes<N>,
    current: SideMods,
    release: SideMods,
    press: SideMods,
) -> SideMods {
    if release & ALT_WIN_SIDES != 0 {
        push_menu_mask(strokes);
    }
    for (i, &vk) in SIDE_VKS.iter().enumerate() {
        if release & (1 << i) != 0 {
            strokes.push(vk, true, Mark::Compensation);
        }
    }
    for (i, &vk) in SIDE_VKS.iter().enumerate() {
        if press & (1 << i) != 0 {
            strokes.push(vk, false, Mark::Compensation);
        }
    }
    (current & !release) | press
}

fn push_menu_mask<const N: usize>(strokes: &mut Strokes<N>) {
    strokes.push(VK_MENU_MASK, false, Mark::Compensation);
    strokes.push(VK_MENU_MASK, true, Mark::Compensation);
}
