//! The indicator's panel: a rounded rectangle drawing a large "あ" —
//! optionally with the target app's exe name under it (ADR 0024) — in the
//! middle of a window, held for a moment and then faded out (design doc
//! §3.3).
//!
//! The window underneath is `overlay_window`'s, shared with the
//! macro-recording banner (ADR 0097). The one Win32 call left here asks
//! where the target window is.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
use windows::core::{PCWSTR, w};

use winremap::ime_indicator_settings::IndicatorSettings;

use crate::overlay_window::{self, Canvas, Handle, Line, OverlayWindow, Placement};
// Panel colours live in `crate::theme` with the rest of the application's,
// shared with the macro-recording banner so the two overlays match.
use crate::theme::{
    OVERLAY_BG as BG_COLOR, OVERLAY_LABEL as LABEL_COLOR, OVERLAY_TEXT as TEXT_COLOR,
};

/// Overlay-window timers: visible hold, then the fade-out steps.
const TIMER_HOLD: usize = 1;
const TIMER_FADE: usize = 2;
const FADE_INTERVAL_MS: u32 = 25;

/// What the panel paints/fades with. `size` is the configured
/// square edge; `width`/`height` are the actual window extent, which grow
/// when a label is shown (ADR 0024).
struct Panel {
    size: i32,
    opacity: u8,
    width: i32,
    height: i32,
    /// UTF-16 exe name under the glyph; empty = glyph only.
    label: Vec<u16>,
}

thread_local! {
    /// Thread-local is enough: the window and its callbacks live on
    /// the indicator thread only.
    static PANEL: RefCell<Panel> = const {
        RefCell::new(Panel {
            size: 96,
            opacity: 200,
            width: 96,
            height: 96,
            label: Vec::new(),
        })
    };
    /// Current alpha while TIMER_FADE is stepping it down.
    static FADE_ALPHA: Cell<u8> = const { Cell::new(0) };
}

fn glyph_font_height(size: i32) -> i32 {
    // Negative = character height, so the glyph scales with the panel
    // regardless of DPI virtualization.
    -(size * 55 / 100)
}

fn label_font_height(size: i32) -> i32 {
    -(size * 16 / 100)
}

/// The extra strip under the glyph square when a label is shown.
fn label_strip_height(size: i32) -> i32 {
    size * 3 / 10
}

/// The (hidden) overlay window; created and used on the indicator thread.
pub struct Overlay {
    window: OverlayWindow<Glyph>,
}

impl Overlay {
    pub fn create() -> windows::core::Result<Self> {
        Ok(Self {
            window: OverlayWindow::create()?,
        })
    }

    /// Positions the panel at the center of `target` and (re)starts the
    /// show → hold → fade cycle. Does nothing when the target's rectangle
    /// cannot be determined (e.g. it just closed).
    pub fn show(&self, target: isize, settings: &IndicatorSettings, label: Option<&str>) {
        let Some((center_x, center_y)) = target_center(target) else {
            return;
        };
        let size = settings.size as i32;
        let label_utf16 = crate::wide::to_wide(label.unwrap_or_default());
        let (width, height) = if label_utf16.is_empty() {
            (size, size)
        } else {
            // Widen to fit the name, within limits; overlong names get an
            // ellipsis (ADR 0024).
            let text_width = self.window.measure(&label_utf16, label_font_height(size));
            (
                (text_width + size / 3).clamp(size, size * 5 / 2),
                size + label_strip_height(size),
            )
        };
        PANEL.with(|panel| {
            *panel.borrow_mut() = Panel {
                size,
                opacity: settings.opacity,
                width,
                height,
                label: label_utf16,
            };
        });
        self.stop_timers();
        self.window.show(&Placement {
            x: center_x - width / 2,
            y: center_y - height / 2,
            width,
            height,
            corner: size / 4,
            opacity: settings.opacity,
        });
        self.window.start_timer(TIMER_HOLD, settings.duration_ms);
    }

    pub fn hide(&self) {
        self.stop_timers();
        self.window.hide();
    }

    fn stop_timers(&self) {
        self.window.stop_timer(TIMER_HOLD);
        self.window.stop_timer(TIMER_FADE);
    }
}

/// Center of `target` via GetWindowRect. The DWM frame bounds would exclude
/// the invisible resize borders, but they come back in *physical* pixels
/// while this thread, pinned DPI-unaware (ADR 0091), and SetWindowPos on
/// it live in virtualized coordinates — on a scaled display that offset pushes the panel off-screen
/// (ADR 0022). GetWindowRect stays in our coordinate space; its few-pixel
/// border skew is invisible in practice.
fn target_center(target: isize) -> Option<(i32, i32)> {
    if target == 0 {
        return None;
    }
    let hwnd = HWND(target as *mut core::ffi::c_void);
    let mut rect = RECT::default();
    // SAFETY: rect is a live local; a stale hwnd makes the call fail, which
    // the `?`-style check handles.
    if unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return None;
    }
    Some(((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2))
}

/// What `overlay_window` calls back for this panel.
struct Glyph;

impl overlay_window::Panel for Glyph {
    const CLASS_NAME: PCWSTR = w!("winremap.ime_indicator");
    const TITLE: PCWSTR = w!("winremap IME indicator");

    /// Fills the panel, draws the centered "あ", and — when configured — the
    /// exe name in the strip under it.
    fn paint(canvas: &Canvas) {
        PANEL.with(|panel| {
            let panel = panel.borrow();
            canvas.fill(BG_COLOR);
            canvas.draw(Line {
                text: &[0x3042], // "あ"
                rect: RECT {
                    left: 0,
                    top: 0,
                    right: panel.width,
                    bottom: panel.size,
                },
                font_height: glyph_font_height(panel.size),
                color: TEXT_COLOR,
                ellipsis: false,
            });
            if panel.label.is_empty() {
                return;
            }
            let margin = panel.size / 8;
            canvas.draw(Line {
                text: &panel.label,
                rect: RECT {
                    left: margin,
                    top: panel.size - panel.size / 12,
                    right: panel.width - margin,
                    bottom: panel.height - panel.size / 15,
                },
                font_height: label_font_height(panel.size),
                color: LABEL_COLOR,
                ellipsis: true,
            });
        });
    }

    /// Hold expiry starts the fade; each fade tick lowers the uniform alpha
    /// until the window hides.
    fn on_timer(window: Handle, id: usize) {
        let opacity = PANEL.with(|panel| panel.borrow().opacity);
        match id {
            TIMER_HOLD => {
                FADE_ALPHA.set(opacity);
                window.stop_timer(TIMER_HOLD);
                window.start_timer(TIMER_FADE, FADE_INTERVAL_MS);
            }
            TIMER_FADE => {
                let step = (opacity / 12).max(8);
                let alpha = FADE_ALPHA.get().saturating_sub(step);
                FADE_ALPHA.set(alpha);
                if alpha == 0 {
                    window.stop_timer(TIMER_FADE);
                    window.hide();
                } else {
                    window.set_opacity(alpha);
                }
            }
            _ => {}
        }
    }
}
