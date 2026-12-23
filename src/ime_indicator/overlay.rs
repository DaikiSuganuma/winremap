//! Overlay window and Win32 plumbing for the indicator thread.
//!
//! Owns everything `unsafe` on that thread: the layered click-through panel
//! (design doc §3.3), its timers, and the thread-message helpers the safe
//! orchestration in mod.rs builds on. The panel is a rounded rectangle
//! drawing a large "あ" — optionally with the target app's exe name under
//! it (ADR 0024) — shown without ever taking focus or input:
//! WS_EX_TRANSPARENT (clicks fall through), WS_EX_NOACTIVATE (no focus
//! steal), WS_EX_TOPMOST, WS_EX_TOOLWINDOW (no taskbar/Alt-Tab entry), and
//! WS_EX_LAYERED with uniform alpha for translucency and the fade-out.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreateRoundRectRgn, CreateSolidBrush, DT_CENTER,
    DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC,
    GetTextExtentPoint32W, HFONT, InvalidateRect, LOGFONTW, PAINTSTRUCT, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetWindowRect, HWND_TOPMOST, KillTimer,
    LWA_ALPHA, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetTimer, SetWindowPos, ShowWindow, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{PCWSTR, w};

use winremap::ime_indicator_settings::IndicatorSettings;

const CLASS_NAME: PCWSTR = w!("winremap.ime_indicator");

/// Overlay-window timers: visible hold, then the fade-out steps.
const TIMER_HOLD: usize = 1;
const TIMER_FADE: usize = 2;
const FADE_INTERVAL_MS: u32 = 25;

// Panel colours live in `crate::theme` with the rest of the application's,
// shared with the macro-recording banner so the two overlays match.
use crate::theme::{
    OVERLAY_BG as BG_COLOR, OVERLAY_LABEL as LABEL_COLOR, OVERLAY_TEXT as TEXT_COLOR,
};

/// What the window procedure paints/fades with. `size` is the configured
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
    /// Thread-local is enough: the overlay window and its wndproc live on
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
    hwnd: HWND,
}

impl Overlay {
    pub fn create() -> windows::core::Result<Self> {
        // Before the window exists: a window keeps the DPI context of the
        // thread at the moment it was created.
        crate::thread_msg::pin_thread_dpi_unaware();
        // SAFETY: wndproc is a static fn valid for the process lifetime.
        // RegisterClassW failing because the class already exists (a
        // restarted indicator thread) is fine — CreateWindowExW below is
        // what actually has to succeed.
        let hwnd = unsafe {
            let instance = GetModuleHandleW(None)?;
            let class = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            let _ = RegisterClassW(&class);
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                CLASS_NAME,
                w!("winremap IME indicator"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )?
        };
        Ok(Self { hwnd })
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
            // ellipsis from DrawTextW (ADR 0024).
            let text_width = self.measure_label(&label_utf16, size);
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
        let x = center_x - width / 2;
        let y = center_y - height / 2;
        // SAFETY: self.hwnd is our live window. The region handle created
        // here is owned by the system after SetWindowRgn.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_HOLD);
            let _ = KillTimer(Some(self.hwnd), TIMER_FADE);
            let radius = size / 4;
            let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
            let _ = SetWindowRgn(self.hwnd, Some(region), false);
            let _ = SetLayeredWindowAttributes(self.hwnd, COLORREF(0), settings.opacity, LWA_ALPHA);
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(self.hwnd), None, true);
            SetTimer(Some(self.hwnd), TIMER_HOLD, settings.duration_ms, None);
        }
    }

    pub fn hide(&self) {
        // SAFETY: self.hwnd is our live window; hiding twice is harmless.
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_HOLD);
            let _ = KillTimer(Some(self.hwnd), TIMER_FADE);
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    /// Pixel width of `label` when drawn at the label font size.
    fn measure_label(&self, label: &[u16], size: i32) -> i32 {
        // SAFETY: the DC is acquired/released in pairs and the font is
        // deselected and deleted before returning; extent is a live local.
        unsafe {
            let hdc = GetDC(Some(self.hwnd));
            if hdc.is_invalid() {
                return 0;
            }
            let font = create_panel_font(label_font_height(size));
            let previous = SelectObject(hdc, font.into());
            let mut extent = SIZE::default();
            let _ = GetTextExtentPoint32W(hdc, label, &mut extent);
            SelectObject(hdc, previous);
            let _ = DeleteObject(font.into());
            ReleaseDC(Some(self.hwnd), hdc);
            extent.cx
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        // SAFETY: created on this thread (DestroyWindow requirement) and
        // destroyed exactly once here.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Center of `target` via GetWindowRect. The DWM frame bounds would exclude
/// the invisible resize borders, but they come back in *physical* pixels
/// while this DPI-unaware process (and SetWindowPos) lives in virtualized
/// coordinates — on a scaled display that offset pushes the panel off-screen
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

/// Yu Gothic UI at the given LOGFONT height; falls back via GDI font
/// substitution if the face is missing.
///
/// SAFETY contract: caller deletes the returned font handle.
unsafe fn create_panel_font(height: i32) -> HFONT {
    let mut font_spec = LOGFONTW {
        lfHeight: height,
        lfWeight: crate::theme::OVERLAY_FONT_WEIGHT,
        ..Default::default()
    };
    crate::wide::copy_face_name(&mut font_spec.lfFaceName, crate::theme::OVERLAY_FONT_FACE);
    // SAFETY: font_spec is a live, fully initialized local.
    unsafe { CreateFontIndirectW(&font_spec) }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            on_timer(hwnd, wparam.0);
            LRESULT(0)
        }
        // SAFETY: forwarding unchanged arguments as the contract requires.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Fills the panel, draws the centered "あ", and — when configured — the
/// exe name in the strip under it.
fn paint(hwnd: HWND) {
    PANEL.with(|panel| {
        let panel = panel.borrow();
        let mut ps = PAINTSTRUCT::default();
        // SAFETY: hwnd is our live window; every GDI object created here is
        // deselected/deleted before EndPaint closes the paint session.
        unsafe {
            let hdc = BeginPaint(hwnd, &mut ps);
            if hdc.is_invalid() {
                return;
            }
            let full = RECT {
                left: 0,
                top: 0,
                right: panel.width,
                bottom: panel.height,
            };
            let brush = CreateSolidBrush(BG_COLOR);
            let _ = FillRect(hdc, &full, brush);
            let _ = DeleteObject(brush.into());
            let _ = SetBkMode(hdc, TRANSPARENT);

            let glyph_font = create_panel_font(glyph_font_height(panel.size));
            let previous_font = SelectObject(hdc, glyph_font.into());
            let _ = SetTextColor(hdc, TEXT_COLOR);
            let mut glyph = [0x3042u16]; // "あ"
            let mut glyph_rect = RECT {
                left: 0,
                top: 0,
                right: panel.width,
                bottom: panel.size,
            };
            let _ = DrawTextW(
                hdc,
                &mut glyph,
                &mut glyph_rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            let _ = SelectObject(hdc, previous_font);
            let _ = DeleteObject(glyph_font.into());

            if !panel.label.is_empty() {
                let label_font = create_panel_font(label_font_height(panel.size));
                let previous_font = SelectObject(hdc, label_font.into());
                let _ = SetTextColor(hdc, LABEL_COLOR);
                // DrawTextW may modify the buffer for the ellipsis case, so
                // draw from a scratch copy.
                let mut label = panel.label.clone();
                let margin = panel.size / 8;
                let mut label_rect = RECT {
                    left: margin,
                    top: panel.size - panel.size / 12,
                    right: panel.width - margin,
                    bottom: panel.height - panel.size / 15,
                };
                let _ = DrawTextW(
                    hdc,
                    &mut label,
                    &mut label_rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
                );
                let _ = SelectObject(hdc, previous_font);
                let _ = DeleteObject(label_font.into());
            }
            let _ = EndPaint(hwnd, &ps);
        }
    });
}

/// Hold expiry starts the fade; each fade tick lowers the uniform alpha
/// until the window hides.
fn on_timer(hwnd: HWND, timer_id: usize) {
    let opacity = PANEL.with(|panel| panel.borrow().opacity);
    match timer_id {
        TIMER_HOLD => {
            FADE_ALPHA.set(opacity);
            // SAFETY: hwnd is our live window; swapping the hold timer for
            // the fade timer on the same window.
            unsafe {
                let _ = KillTimer(Some(hwnd), TIMER_HOLD);
                SetTimer(Some(hwnd), TIMER_FADE, FADE_INTERVAL_MS, None);
            }
        }
        TIMER_FADE => {
            let step = (opacity / 12).max(8);
            let alpha = FADE_ALPHA.get().saturating_sub(step);
            FADE_ALPHA.set(alpha);
            // SAFETY: hwnd is our live window.
            unsafe {
                if alpha == 0 {
                    let _ = KillTimer(Some(hwnd), TIMER_FADE);
                    let _ = ShowWindow(hwnd, SW_HIDE);
                } else {
                    let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), alpha, LWA_ALPHA);
                }
            }
        }
        _ => {}
    }
}
