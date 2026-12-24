//! `SendInput` wrapper: sends the strokes `winremap::strokes` decided on,
//! and paces macros. Which keys go out, and in what order, is not decided
//! here (ADR 0098).
//!
//! Called from inside the keyboard hook callback, so everything here works on
//! fixed-size stack arrays — no allocation, no locking (AGENTS.md invariant 2).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAP_VIRTUAL_KEY_TYPE, MapVirtualKeyW, SendInput,
    VIRTUAL_KEY,
};

// The modifier arithmetic lives in the library (v1.1 plan B4); the names the
// hook and the macro recorder used to take from here are re-exported so they
// keep reading as the sender's vocabulary.
pub use winremap::keymap::sides::{ModAdjustment, SideMods};
use winremap::keymap::sides::{SIDE_VKS, is_extended};
use winremap::keymap::{KeyCombo, MAX_MACRO_LEN};
use winremap::recorder::MAX_RECORDED_LEN;
use winremap::strokes::replay::Keyboard;
use winremap::strokes::{self, MACRO_STROKES, Mark, Stroke, Strokes};

/// `dwExtraInfo` marker on events we inject as remap output (the substitute
/// key, or a modifier acting as one). The hook feeds these back into its
/// logical modifier tracking so remapped modifiers still form chords.
pub const MARKER_REMAP: usize = 0x57524D00; // "WRM\0"
/// Marker for transient lift/restore compensation events. These must NOT be
/// tracked: they change what applications see, not which chord is logically
/// held (ADR 0006).
pub const MARKER_COMPENSATION: usize = 0x57524D01;

/// Opt-in pause between macro strokes (`macro_delay_ms` in the config or
/// `--macro-delay`, ADR 0018/0019). Non-zero values deliberately block
/// inside the hook callback — a bounded, explicit exception to invariant 2
/// for apps that mishandle burst-injected macros.
static MACRO_DELAY_MS: AtomicU32 = AtomicU32::new(0);

pub fn set_macro_delay(ms: u32) {
    MACRO_DELAY_MS.store(
        ms.min(winremap::keymap::MAX_MACRO_DELAY_MS),
        Ordering::Relaxed,
    );
}

/// Precomputed VK→scan-code table. Scan codes matter because terminal apps
/// and games read them instead of the VK; computing them per keystroke would
/// put a Win32 call inside the hook.
static SCAN_CODES: OnceLock<[u16; 256]> = OnceLock::new();

/// Must be called once at startup, before the keyboard hook is installed.
pub fn init_scan_codes() {
    SCAN_CODES.get_or_init(|| {
        let mut table = [0u16; 256];
        for (vk, entry) in table.iter_mut().enumerate() {
            // MAPVK_VK_TO_VSC == 0. SAFETY: no pointers involved; unknown VKs
            // simply map to 0, which SendInput accepts.
            *entry = unsafe { MapVirtualKeyW(vk as u32, MAP_VIRTUAL_KEY_TYPE(0)) } as u16;
        }
        table
    });
}

fn scan_code(vk: u16) -> u16 {
    // Fallback 0 only happens if init_scan_codes was skipped; events still
    // work for VK-reading apps, so don't panic inside the hook.
    SCAN_CODES.get().map_or(0, |t| t[usize::from(vk) & 0xFF])
}

fn key_input(stroke: Stroke) -> INPUT {
    let Stroke { vk, up, mark } = stroke;
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    if is_extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan_code(vk),
                dwFlags: flags,
                time: 0,
                dwExtraInfo: match mark {
                    Mark::Remap => MARKER_REMAP,
                    Mark::Compensation => MARKER_COMPENSATION,
                },
            },
        },
    }
}

/// Sends `strokes` as one `SendInput` call, so no real input interleaves.
/// `N` is the list's own capacity: the events are built on the stack.
fn send<const N: usize>(strokes: &Strokes<N>) {
    let strokes = strokes.as_slice();
    if strokes.is_empty() {
        return;
    }
    let mut inputs = [INPUT::default(); N];
    for (input, stroke) in inputs.iter_mut().zip(strokes) {
        *input = key_input(*stroke);
    }
    // SAFETY: the slice points at initialized INPUT structs on our stack.
    let sent = unsafe {
        SendInput(
            &inputs[..strokes.len()],
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    // A short send means the input queue was blocked (e.g. secure desktop);
    // nothing safe to do from inside the hook, and retrying could reorder
    // events, so drop it.
    let _ = sent;
}

/// The press of an exact-rule target ([`strokes::exact_down`]).
pub fn send_exact_down(target: KeyCombo, adjustment: ModAdjustment) {
    send(&strokes::exact_down(target, adjustment));
}

/// Auto-repeat of an already-pressed exact-rule target: modifiers were
/// already adjusted at the initial press, so only the key repeats.
pub fn send_exact_repeat(target_vk: u16) {
    send(&strokes::key_only(target_vk, false));
}

/// The release of an exact-rule target ([`strokes::exact_up`]).
pub fn send_exact_up(target: KeyCombo, adjustment: ModAdjustment, still_held: SideMods) {
    send(&strokes::exact_up(target, adjustment, still_held));
}

/// Replaces a physical Alt/Win key-up whose chord we consumed: the hook
/// suppresses the physical release and this emits `[mask, up]` as one ordered
/// batch (ADR 0015).
pub fn send_masked_modifier_up(vk: u16) {
    send(&strokes::masked_modifier_up(vk));
}

/// Bare-key rule output: substitute the key only, leave modifiers alone
/// (config-spec §3.2).
pub fn send_key_only(target_vk: u16, up: bool) {
    send(&strokes::key_only(target_vk, up));
}

/// Macro output (ADR 0012): taps each chord once, in one `SendInput` batch
/// so real keystrokes cannot interleave. Modifiers move by *diff* between
/// elements instead of a full lift/re-press per element (ADR 0017): a macro
/// like C-Right → C-Left → C-S-Right with Ctrl physically held never touches
/// Ctrl at all, which keeps apps that sample modifier state asynchronously
/// from misreading the chord. Runs entirely within one hook callback, so
/// `held` cannot change midway.
pub fn send_sequence(sequence: &[KeyCombo], held: SideMods) {
    let mut strokes = Strokes::<MACRO_STROKES>::default();
    let mut current = held;
    for combo in sequence.iter().take(MAX_MACRO_LEN) {
        current = strokes::push_tap(&mut strokes, current, *combo);
        // Paced mode flushes per stroke and waits, giving slow apps time to
        // process each chord (ADR 0018). Physical input cannot overtake the
        // macro: it stays blocked while this callback runs.
        if macro_delay().is_some() {
            send(&strokes);
            strokes.clear();
            pause();
        }
    }
    strokes::push_restore(&mut strokes, current, held);
    send(&strokes);
}

/// Replay of a recorded macro (ADR 0043). Without pacing it produces the same
/// event stream as [`send_sequence`]; with it, real keys arrive between the
/// commands, which [`strokes::replay`] allows for (ADR 0099).
///
/// Only ever called from the macro-record thread: at the maximum pacing a
/// full recording takes 300 ms, which inside the hook callback would reach
/// `LowLevelHooksTimeout` and get the hook dropped by Windows (ADR 0044).
pub fn send_recorded(commands: &[KeyCombo]) {
    let len = commands.len().min(MAX_RECORDED_LEN);
    strokes::replay::replay(&commands[..len], macro_delay().is_some(), &mut Desktop);
}

/// The pause between macro strokes, or `None` when they go out together.
fn macro_delay() -> Option<Duration> {
    let delay_ms = MACRO_DELAY_MS.load(Ordering::Relaxed);
    (delay_ms > 0).then(|| Duration::from_millis(u64::from(delay_ms)))
}

fn pause() {
    if let Some(delay) = macro_delay() {
        std::thread::sleep(delay);
    }
}

/// The real keyboard, as a replay sees it.
struct Desktop;

impl Keyboard for Desktop {
    fn visible(&self) -> SideMods {
        let mut down = 0;
        for (i, &vk) in SIDE_VKS.iter().enumerate() {
            // SAFETY: no pointers involved; any virtual-key code is valid.
            let state = unsafe { GetAsyncKeyState(i32::from(vk)) };
            // The sign bit is "down now"; the lowest one is history.
            if state < 0 {
                down |= 1 << i;
            }
        }
        down
    }

    fn held(&self) -> SideMods {
        crate::hook::held_sides()
    }

    fn send<const N: usize>(&mut self, strokes: &Strokes<N>) {
        send(strokes);
    }

    fn pause(&mut self) {
        pause();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a stroke says has to survive the trip into Win32's terms. The
    /// order is the library's business and tested there.
    #[test]
    fn a_stroke_becomes_the_event_it_names() {
        let event = |vk, up, mark| {
            let input = key_input(Stroke { vk, up, mark });
            assert_eq!(input.r#type, INPUT_KEYBOARD);
            // SAFETY: `key_input` fills the keyboard variant of the union.
            unsafe { input.Anonymous.ki }
        };

        let back = event(0x08, false, Mark::Remap);
        assert_eq!(back.wVk.0, 0x08);
        assert_eq!(back.dwFlags, KEYBD_EVENT_FLAGS(0));
        assert_eq!(back.dwExtraInfo, MARKER_REMAP);

        // The right Ctrl is an extended key; without the flag it is the left.
        let rctrl = event(0xA3, true, Mark::Compensation);
        assert_eq!(rctrl.wVk.0, 0xA3);
        assert_eq!(rctrl.dwFlags, KEYEVENTF_KEYUP | KEYEVENTF_EXTENDEDKEY);
        assert_eq!(rctrl.dwExtraInfo, MARKER_COMPENSATION);
    }
}
