//! The recording/replay banner: a strip at the bottom of a monitor saying
//! what the macro recorder is doing (ADR 0044).
//!
//! It follows the foreground window's monitor: on a multi-monitor desk a
//! banner pinned to the primary display is easy to miss, and missing it is
//! exactly the failure mode the banner exists to prevent (owner decision
//! 2026-07-21, design doc §6.2).
//!
//! The window underneath is `overlay_window`'s, shared with the IME
//! indicator (ADR 0097), but the panel is deliberately its own (design doc
//! §6.1): that one is built to hold and then fade out, while this one must
//! stay up for as long as a recording runs (ADR 0043 decision 3). It also
//! carries a variable-length line rather than a single glyph.

use std::cell::RefCell;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{PCWSTR, w};

use crate::overlay_window::{Canvas, Handle, Line, OverlayWindow, Panel, Placement};
// Colours and metrics live in `crate::theme`, alongside the rest of the
// application's, so they can be read and adjusted in one place.
use crate::theme::{
    BANNER_FONT_HEIGHT as FONT_HEIGHT, BANNER_HEIGHT as HEIGHT,
    BANNER_MARGIN_BOTTOM as MARGIN_BOTTOM, BANNER_MAX_WIDTH_PERCENT as MAX_WIDTH_PERCENT,
    BANNER_OPACITY as OPACITY, BANNER_PADDING_X as PADDING_X, OVERLAY_BG as BG_COLOR,
    OVERLAY_TEXT as TEXT_COLOR,
};

/// Hides the banner after a message that is not a state — the limit notice
/// and the cancellation notice (design doc §6.3).
const TIMER_HIDE: usize = 1;

thread_local! {
    /// The line being displayed. Thread-local is enough: the window and its
    /// callbacks live on the macro-record thread only.
    static TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

pub struct Banner {
    window: OverlayWindow<Strip>,
}

impl Banner {
    pub fn create() -> windows::core::Result<Self> {
        Ok(Self {
            window: OverlayWindow::create()?,
        })
    }

    /// Shows `text` at the bottom of the foreground window's monitor. `auto_hide_ms`
    /// hides it again after a delay; `None` leaves it up until told
    /// otherwise, which is what a running recording needs.
    ///
    /// Paints synchronously before returning, because the caller may go
    /// straight into a paced replay and stop pumping messages for as long
    /// as it lasts (design doc §6.4).
    pub fn show(&self, text: &str, auto_hide_ms: Option<u32>) {
        let text = crate::wide::to_wide(text);
        let work = work_area();

        let max_width = (work.right - work.left) * MAX_WIDTH_PERCENT / 100;
        let width =
            (self.window.measure(&text, FONT_HEIGHT) + PADDING_X * 2).clamp(0, max_width.max(1));
        TEXT.with(|slot| *slot.borrow_mut() = text);
        self.window.stop_timer(TIMER_HIDE);
        self.window.show(&Placement {
            x: (work.left + work.right) / 2 - width / 2,
            y: work.bottom - HEIGHT - MARGIN_BOTTOM,
            width,
            height: HEIGHT,
            corner: HEIGHT / 2,
            opacity: OPACITY,
        });
        self.window.paint_now();
        if let Some(delay) = auto_hide_ms {
            self.window.start_timer(TIMER_HIDE, delay);
        }
    }

    pub fn hide(&self) {
        self.window.stop_timer(TIMER_HIDE);
        self.window.hide();
    }
}

/// Work area (screen minus taskbar) of the monitor showing the foreground
/// window — the app whose keystrokes are being recorded or replayed.
///
/// Falls back to the primary monitor when there is no foreground window, and
/// to a plausible rectangle if even that query fails; either only misplaces
/// the banner rather than losing it.
fn work_area() -> RECT {
    // SAFETY: GetForegroundWindow has no preconditions; a null HWND makes
    // MonitorFromWindow fall back to the primary monitor, which is what the
    // flag below asks for.
    let hwnd = unsafe { GetForegroundWindow() };
    // SAFETY: monitor comes from MonitorFromWindow, and cbSize is set as
    // GetMonitorInfoW requires.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            return info.rcWork;
        }
    }
    primary_work_area()
}

fn primary_work_area() -> RECT {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    // SAFETY: rect is a live local of the size SPI_GETWORKAREA writes; a
    // failure leaves the fallback above untouched.
    let _ = unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut rect).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    rect
}

/// The foreground window, for naming the app the banner is talking about.
/// Safe from this thread: it only reads global window state.
pub fn foreground_window() -> isize {
    // SAFETY: no preconditions; a null HWND means "no foreground window".
    unsafe { GetForegroundWindow() }.0 as isize
}

/// What `overlay_window` calls back for this panel.
struct Strip;

impl Panel for Strip {
    const CLASS_NAME: PCWSTR = w!("winremap.macro_record_banner");
    const TITLE: PCWSTR = w!("winremap macro recording");

    fn paint(canvas: &Canvas) {
        canvas.fill(BG_COLOR);
        TEXT.with(|text| {
            canvas.draw(Line {
                text: &text.borrow(),
                rect: RECT {
                    left: PADDING_X,
                    top: 0,
                    right: canvas.area.right - PADDING_X,
                    bottom: canvas.area.bottom,
                },
                font_height: FONT_HEIGHT,
                color: TEXT_COLOR,
                ellipsis: true,
            });
        });
    }

    fn on_timer(window: Handle, id: usize) {
        if id == TIMER_HIDE {
            window.stop_timer(TIMER_HIDE);
            window.hide();
        }
    }
}
