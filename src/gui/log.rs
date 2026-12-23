//! The tray's "Show log" window: a live view of debug output for users who did
//! not start WinRemap from a terminal (ADR 0029).
//!
//! **Nothing here names a GUI toolkit** (ADR 0093): this is the buffer, what
//! a line is, what the window's controls do and what they leave in the log.
//! The window itself is `gui::gpui`'s `log_window`, which draws [`view::rows`].

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::hook;
use crate::i18n;

/// Bounded so a long debug session cannot grow the buffer without limit.
/// Counts hidden lines too: the mechanics are buffered whether or not the
/// detailed view is showing, so that ticking the box explains what already
/// happened. A remapped keystroke is five or six lines that way, which is
/// why this is not the 5000 it was when only decisions were kept.
const MAX_LINES: usize = 20_000;

/// Whether the window is showing. Tells `emit` whether anyone is listening and
/// keeps a second click from re-seeding the buffer.
static OPEN: AtomicBool = AtomicBool::new(false);

/// Set by `request_open`, consumed by the GUI thread when it next brings its
/// windows in line with what is wanted.
static FOCUS_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Whether `--debug` was on the command line.
///
/// Two jobs: closing the window restores this rather than assuming debug
/// should go off, and it is what opens the console transcript. Printing is
/// tied to the flag rather than to having a terminal, so that starting
/// WinRemap from a shell is as quiet as starting it from Explorer, and
/// `--debug` is the one way to ask for the running commentary (ADR 0058).
static CLI_DEBUG: AtomicBool = AtomicBool::new(false);

/// Stick to the newest line unless the user scrolls up to read history. Not
/// part of the window: it survives the window being closed and opened again.
static FOLLOW_TAIL: AtomicBool = AtomicBool::new(true);

/// Show the mechanics as well as the decisions (ADR 0057). Off by default:
/// the question the log usually answers is "what did WinRemap do with that
/// key", and one line per key is the shortest way to answer it.
///
/// Every line is buffered either way, so ticking the box shows the detail
/// behind keys already pressed rather than only future ones — which is what
/// makes it useful when something has just gone wrong.
static DETAILED: AtomicBool = AtomicBool::new(false);

/// Goes up every time the buffer changes. The window compares it with
/// the value it last drew, which is how it knows there is something new
/// without taking the buffer's lock on every tick.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// The startup banner. Kept because the buffer is emptied every time the
/// window closes, and "when did this session start" has to survive that.
static SESSION_START: OnceLock<String> = OnceLock::new();

/// What a line is. Decides how it is drawn, and whether the simple view
/// shows it at all (ADR 0057).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Session banner, hints, warnings — the window's own furniture. Carries
    /// its own wording, so it gets neither a stamp nor a tag.
    Note,
    /// Something the user did: a tray pick, a button, a checkbox in this
    /// window, or bringing another application to the front. These are the
    /// landmarks people scroll to when asking "why did that happen".
    Action,
    /// What WinRemap decided about one key. The simple view is these.
    Decision,
    /// The mechanics behind a decision: the physical events that arrived and
    /// the ones WinRemap sent in reply.
    Detail,
}

/// Whether a line belongs in the view the checkbox currently selects.
fn visible(kind: Kind, detailed: bool) -> bool {
    detailed || kind != Kind::Detail
}

fn note(text: String) -> Line {
    Line {
        kind: Kind::Note,
        tag: "",
        at: "".into(),
        text: text.into(),
    }
}

struct Line {
    kind: Kind,
    /// The gutter tag, already localized. Empty for notes.
    tag: &'static str,
    /// `HH:MM:SS.mmm`. Empty for notes, which carry their own stamp or none.
    ///
    /// Shared rather than owned, like the text: the window draws from a
    /// copy of the visible lines, and a copy of twenty thousand lines should
    /// cost twenty thousand reference counts, not as many allocations.
    at: Arc<str>,
    text: Arc<str>,
}

fn buffer() -> &'static Mutex<VecDeque<Line>> {
    static BUFFER: OnceLock<Mutex<VecDeque<Line>>> = OnceLock::new();
    BUFFER.get_or_init(|| Mutex::new(VecDeque::new()))
}

/// Records the line the window opens with. Called once, at startup.
pub fn set_session_start(line: &str) {
    let _ = SESSION_START.set(line.to_owned());
}

/// Records the startup `--debug` value so the window can restore it on close.
pub fn set_cli_debug(enabled: bool) {
    CLI_DEBUG.store(enabled, Ordering::Relaxed);
}

pub fn is_open() -> bool {
    OPEN.load(Ordering::Relaxed)
}

// ---- Writing a line ------------------------------------------------------
//
// Everything that writes to the log goes through `record` below. It used to
// be one console call per caller, each formatting its own prefix, which is
// how the terminal and the window came to say different things about the same
// event (owner request 2026-07-29). Now there is one line, formatted once, and
// the two outputs differ only in that the window has columns to put it in.

/// A line of the log, wherever it can be read: the console under `--debug`,
/// and the window while it is open. With neither, it evaporates — that is the
/// intended silent-launch behavior.
///
/// This one is furniture — session banners, notices — so it carries no stamp
/// and no tag; it is expected to read as written.
///
/// Called from the message loop, the GUI thread and the indicator thread,
/// never from the hook callback.
pub fn emit(text: &str) {
    record(Kind::Note, "", text);
}

/// Adds a line to the window only. For messages that already reached the user
/// some other way (a dialog, `eprintln!`) but belong in the transcript too —
/// printing them again would double them in a terminal.
pub fn push(text: &str) {
    for part in text.split('\n') {
        store(note(part.to_owned()));
    }
}

/// A line for something the user did: a tray menu pick, a button press, a
/// window brought to the front. The tag is what makes these stand out among
/// the key traffic.
pub fn action(message: &str) {
    record(Kind::Action, i18n::t().log_action_prefix, message);
}

/// A line of the running commentary: which stream it belongs to (`tag`) and
/// whether the simple view keeps it (`kind`). Called from the message loop
/// when the hook's event ring is drained (ADR 0016) and when the foreground
/// window changes — never from the hook itself.
pub fn tagged(kind: Kind, tag: &'static str, text: &str) {
    record(kind, tag, text);
}

/// The one place a log line is made. Stamps it, prints it, files it.
///
/// Split on newlines, because the window draws one buffer entry as one row of
/// fixed height — a multi-line message would otherwise overflow its row and
/// push every row below it out of place.
fn record(kind: Kind, tag: &'static str, text: &str) {
    // Notes carry their own stamp or none, and asking the clock costs a
    // Win32 call, so it is only made for the lines that show one.
    let at: Arc<str> = match kind {
        Kind::Note => "".into(),
        _ => crate::clock::local_time_of_day().into(),
    };
    for part in text.split('\n') {
        let line = Line {
            kind,
            tag,
            at: at.clone(),
            text: part.into(),
        };
        // Formatted by the same function the clipboard uses, so a terminal
        // transcript and a pasted one are the same text.
        if CLI_DEBUG.load(Ordering::Relaxed) {
            crate::notify::console_line(&as_text(&line));
        }
        store(line);
    }
}

/// Files a line in the buffer the window draws from. Dropped when the window
/// is closed: the buffer is emptied on close anyway, so keeping it filled
/// would only grow the heap for a window nobody is looking at.
fn store(line: Line) {
    if !OPEN.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(mut lines) = buffer().lock() {
        if lines.len() >= MAX_LINES {
            lines.pop_front();
        }
        lines.push_back(line);
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

/// Marks the window as wanted; the caller wakes the GUI thread, which
/// creates it. Clicking again while it is up only raises it, keeping the transcript.
pub fn request_open() {
    if !OPEN.swap(true, Ordering::SeqCst) {
        // Read before the lock: both of these take locks of their own, and
        // the config file is worth reading fresh — the address bar can switch
        // it while WinRemap runs (ADR 0050), so the window has to say which
        // file is loaded *now* rather than which one it started with.
        let config = i18n::log_active_config(&super::active_config_path(), keymap_count());
        if let Ok(mut lines) = buffer().lock() {
            lines.clear();
            if let Some(start) = SESSION_START.get() {
                lines.push_back(note(start.clone()));
            }
            // The window is usually opened long after launch, and the line
            // that named the config file scrolled past before anyone could
            // read it — a reload said which file it read while startup never
            // did (owner decision, v0.5 plan §4 item 5).
            lines.push_back(note(config));
            lines.push_back(note(i18n::t().log_window_hint.to_owned()));
            REVISION.fetch_add(1, Ordering::Relaxed);
        }
        hook::set_debug(true);
    }
    FOCUS_REQUESTED.store(true, Ordering::SeqCst);
}

/// Whether the window was asked to come to the front since the last call.
pub(super) fn take_focus_request() -> bool {
    FOCUS_REQUESTED.swap(false, Ordering::SeqCst)
}

/// How many keymaps the running table holds, for the line above. Zero before
/// the first load, which is a state the window can be opened in.
fn keymap_count() -> usize {
    hook::REMAP_TABLE
        .load()
        .as_ref()
        .map_or(0, |table| table.keymaps.len())
}

/// Debug logging goes back to whatever the command line asked for and the
/// buffer is released. Called when the user closes the window and when the
/// whole GUI loop dies.
pub fn on_closed() {
    // Before the flag drops: `push` ignores lines while the window is down, so
    // this is the last moment the closing can be recorded. It still reaches a
    // terminal, which is where a closed window's transcript lives.
    if OPEN.load(Ordering::SeqCst) {
        action(&i18n::action_closed(i18n::t().log_window_title));
    }
    OPEN.store(false, Ordering::SeqCst);
    hook::set_debug(CLI_DEBUG.load(Ordering::Relaxed));
    if let Ok(mut lines) = buffer().lock() {
        lines.clear();
    }
}

// ---- What the window's controls do --------------------------------------
//
// Here rather than in the window, so a control does the same thing and
// leaves the same line whatever draws it.

/// The "follow newest" checkbox.
fn set_follow_tail(on: bool) {
    FOLLOW_TAIL.store(on, Ordering::Relaxed);
    // Logged like any other control: the answer to "why did the log stop
    // moving" is a line in the log itself (owner request 2026-07-29).
    action(&i18n::action_toggled(i18n::t().log_window_follow, on));
}

/// The "every event" checkbox.
fn set_detailed(on: bool) {
    DETAILED.store(on, Ordering::Relaxed);
    action(&i18n::action_toggled(i18n::t().log_window_detailed, on));
}

/// The "clear" button.
fn clear() {
    if let Ok(mut lines) = buffer().lock() {
        lines.clear();
        REVISION.fetch_add(1, Ordering::Relaxed);
    }
    // Outside the lock, and after the clear: `action` takes the same mutex —
    // locking it twice on this thread would hang the window — and a line
    // written before the clear would be the one thing the clear removed.
    action(&i18n::action_log_cleared());
}

/// The text the "copy" button puts on the clipboard, and the line that says
/// so. `None` only if the buffer's lock is poisoned.
///
/// What is on screen, not what is in the buffer: a reader pasting a log into
/// an issue means the one they were just looking at.
fn copy_text(detailed: bool) -> Option<String> {
    let copied: Vec<String> = buffer()
        .lock()
        .ok()?
        .iter()
        .filter(|line| visible(line.kind, detailed))
        .map(as_text)
        .collect();
    // Says how much was taken, so a paste that looks short can be checked
    // against a number.
    action(&i18n::action_log_copied(copied.len()));
    Some(copied.join("\r\n"))
}

// ---- What the window reads -----------------------------------------------

/// One line as the window draws it.
pub(super) struct Row {
    pub kind: Kind,
    pub tag: &'static str,
    /// Empty when it equals the stamp of the row above: a column of stamps
    /// then reads as groups. Everything WinRemap did in reply to one press
    /// shares a moment, and the reply to the release starts a new one.
    /// Repeating the number on every line hid exactly that (owner request
    /// 2026-07-28).
    pub at: Arc<str>,
    pub text: Arc<str>,
}

pub(super) mod view {
    //! The log as the window sees it: the state of its two checkboxes,
    //! what its buttons do, and the lines to draw.

    use super::*;

    pub fn follow_tail() -> bool {
        FOLLOW_TAIL.load(Ordering::Relaxed)
    }

    pub fn detailed() -> bool {
        DETAILED.load(Ordering::Relaxed)
    }

    pub fn set_follow_tail(on: bool) {
        super::set_follow_tail(on);
    }

    pub fn set_detailed(on: bool) {
        super::set_detailed(on);
    }

    pub fn clear() {
        super::clear();
    }

    pub fn copy_text(detailed: bool) -> Option<String> {
        super::copy_text(detailed)
    }

    /// Changes whenever [`rows`] would return something different.
    pub fn revision() -> u64 {
        REVISION.load(Ordering::Relaxed)
    }

    /// The lines the current view shows, oldest first.
    pub fn rows(detailed: bool) -> Vec<Row> {
        let Ok(lines) = buffer().lock() else {
            return Vec::new();
        };
        let mut rows: Vec<Row> = Vec::with_capacity(lines.len());
        let mut above: Option<&Arc<str>> = None;
        for line in lines.iter().filter(|line| visible(line.kind, detailed)) {
            let repeated = above.is_some_and(|above| *above == line.at);
            rows.push(Row {
                kind: line.kind,
                tag: line.tag,
                at: if repeated { "".into() } else { line.at.clone() },
                text: line.text.clone(),
            });
            above = Some(&line.at);
        }
        rows
    }
}

/// The row as one line of text, for the clipboard. Every line keeps its
/// stamp, unlike the window, which drops repeats: a pasted log has no row
/// above it to inherit from.
fn as_text(line: &Line) -> String {
    match line.kind {
        Kind::Note => line.text.to_string(),
        Kind::Detail => format!("{} {} {}", line.at, line.tag, indent(&line.text)),
        _ => format!("{} {} {}", line.at, line.tag, line.text),
    }
}

/// The clipboard's stand-in for the indent the window draws.
fn indent(text: &str) -> String {
    format!("  {text}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(kind: Kind, tag: &'static str, text: &str) -> Line {
        Line {
            kind,
            tag,
            at: "15:42:07.318".into(),
            text: text.into(),
        }
    }

    #[test]
    fn the_simple_view_keeps_everything_but_the_mechanics() {
        for kind in [Kind::Note, Kind::Action, Kind::Decision] {
            assert!(
                visible(kind, false),
                "{kind:?} must survive the simple view"
            );
        }
        assert!(!visible(Kind::Detail, false));
    }

    #[test]
    fn the_detailed_view_keeps_every_kind() {
        for kind in [Kind::Note, Kind::Action, Kind::Decision, Kind::Detail] {
            assert!(
                visible(kind, true),
                "{kind:?} must survive the detailed view"
            );
        }
    }

    /// The clipboard has no columns, so it has to carry the stamp and the tag
    /// as text — someone pasting a log into an issue is pasting the evidence
    /// that two lines happened at different moments.
    #[test]
    fn copied_lines_carry_the_stamp_and_the_tag() {
        assert_eq!(
            as_text(&line(Kind::Decision, "[判定]", "C-n → Down に置換")),
            "15:42:07.318 [判定] C-n → Down に置換"
        );
        assert_eq!(
            as_text(&line(Kind::Detail, "[注入]", "Down ↓（置換）")),
            "15:42:07.318 [注入]   Down ↓（置換）"
        );
    }

    /// A note is the window's own furniture — the session banner carries its
    /// own full stamp, so a second one would be noise.
    #[test]
    fn copied_notes_stay_as_they_were_written() {
        assert_eq!(
            as_text(&note("WinRemap v0.5.0".to_owned())),
            "WinRemap v0.5.0"
        );
    }
}
