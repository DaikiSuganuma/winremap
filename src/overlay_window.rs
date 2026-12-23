//! The plumbing behind the two panels WinRemap floats over other
//! applications: the IME indicator and the macro-recording banner
//! (ADR 0097). A click-through, never-activated, always-on-top window, its
//! timers, and the GDI calls that fill it.
//!
//! What a panel looks like, where it stands and how it goes away again is
//! each panel's own business (ADR 0043 decision 3) — they share the pipes,
//! not the design.

use std::marker::PhantomData;
use std::ops::Deref;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreateRoundRectRgn, CreateSolidBrush, DT_CENTER,
    DT_END_ELLIPSIS, DT_SINGLELINE, DT_VCENTER, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC,
    GetTextExtentPoint32W, HDC, HFONT, InvalidateRect, LOGFONTW, PAINTSTRUCT, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, SetWindowRgn, TRANSPARENT, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, HWND_TOPMOST, KillTimer,
    LWA_ALPHA, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes,
    SetTimer, SetWindowPos, ShowWindow, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::PCWSTR;

/// What makes one panel different from the other.
pub trait Panel {
    const CLASS_NAME: PCWSTR;
    const TITLE: PCWSTR;

    /// Draws the whole panel. Called on the thread that created the window.
    fn paint(canvas: &Canvas);

    /// One of the panel's own timers fired; it keeps firing until killed.
    fn on_timer(window: Handle, id: usize);
}

/// Owns the (initially hidden) window, on the thread that created it.
pub struct OverlayWindow<P: Panel> {
    handle: Handle,
    panel: PhantomData<P>,
}

impl<P: Panel> OverlayWindow<P> {
    pub fn create() -> windows::core::Result<Self> {
        // Before the window exists: a window keeps the DPI context of the
        // thread at the moment it was created.
        crate::thread_msg::pin_thread_dpi_unaware();
        // SAFETY: no preconditions; `None` asks for this exe's own handle.
        let instance = unsafe { GetModuleHandleW(None) }?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc::<P>),
            hInstance: instance.into(),
            lpszClassName: P::CLASS_NAME,
            ..Default::default()
        };
        // Failing because the class already exists (a restarted feature
        // thread) is fine — CreateWindowExW below is what has to succeed.
        // SAFETY: class is a live local, and wndproc is a static fn valid
        // for the process lifetime.
        let _ = unsafe { RegisterClassW(&class) };
        // SAFETY: the class name and title are static strings; every other
        // pointer argument is `None`.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                P::CLASS_NAME,
                P::TITLE,
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        }?;
        Ok(Self {
            handle: Handle(hwnd),
            panel: PhantomData,
        })
    }
}

impl<P: Panel> Deref for OverlayWindow<P> {
    type Target = Handle;

    fn deref(&self) -> &Handle {
        &self.handle
    }
}

impl<P: Panel> Drop for OverlayWindow<P> {
    fn drop(&mut self) {
        // SAFETY: created on this thread (DestroyWindow requirement — the
        // raw handle keeps this type from being sent to another) and
        // destroyed exactly once here.
        let _ = unsafe { DestroyWindow(self.handle.0) };
    }
}

/// Where a panel stands and how it is shaped.
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Diameter of the rounded corners.
    pub corner: i32,
    pub opacity: u8,
}

/// The window as its owner and its own callbacks see it. Only this module
/// makes one, always from a window it created.
#[derive(Clone, Copy)]
pub struct Handle(HWND);

impl Handle {
    /// Shapes, places and shows the window without activating it, and marks
    /// all of it for painting.
    pub fn show(self, at: &Placement) {
        // SAFETY: plain integers in, a region handle out.
        let region =
            unsafe { CreateRoundRectRgn(0, 0, at.width + 1, at.height + 1, at.corner, at.corner) };
        // SAFETY: our window; the system owns the region from here on.
        let _ = unsafe { SetWindowRgn(self.0, Some(region), false) };
        self.set_opacity(at.opacity);
        // SAFETY: our window.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                at.x,
                at.y,
                at.width,
                at.height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
        // SAFETY: our window; `None` means all of it.
        let _ = unsafe { InvalidateRect(Some(self.0), None, true) };
    }

    /// Paints now rather than when the thread next pumps messages.
    pub fn paint_now(self) {
        // SAFETY: our window.
        let _ = unsafe { UpdateWindow(self.0) };
    }

    /// Hiding twice is harmless.
    pub fn hide(self) {
        // SAFETY: our window.
        let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
    }

    pub fn set_opacity(self, opacity: u8) {
        // SAFETY: our window, created with WS_EX_LAYERED.
        let _ = unsafe { SetLayeredWindowAttributes(self.0, COLORREF(0), opacity, LWA_ALPHA) };
    }

    pub fn start_timer(self, id: usize, interval_ms: u32) {
        // SAFETY: our window; no callback, so it arrives as WM_TIMER.
        unsafe { SetTimer(Some(self.0), id, interval_ms, None) };
    }

    /// Stopping a timer that is not running is harmless.
    pub fn stop_timer(self, id: usize) {
        // SAFETY: our window.
        let _ = unsafe { KillTimer(Some(self.0), id) };
    }

    /// Pixel width of `text` in the panels' font at `font_height`; 0 when it
    /// cannot be measured.
    pub fn measure(self, text: &[u16], font_height: i32) -> i32 {
        // SAFETY: our window; released below.
        let hdc = unsafe { GetDC(Some(self.0)) };
        if hdc.is_invalid() {
            return 0;
        }
        let mut extent = SIZE::default();
        with_font(hdc, font_height, || {
            // SAFETY: hdc is live, and text and extent outlive the call.
            let _ = unsafe { GetTextExtentPoint32W(hdc, text, &mut extent) };
        });
        // SAFETY: acquired above for the same window.
        unsafe { ReleaseDC(Some(self.0), hdc) };
        extent.cx
    }
}

/// A line of text to draw, centred both ways in `rect`.
pub struct Line<'a> {
    pub text: &'a [u16],
    pub rect: RECT,
    /// LOGFONT height; negative means character height.
    pub font_height: i32,
    pub color: COLORREF,
    /// Ends a line that does not fit in "…" instead of cutting it off.
    pub ellipsis: bool,
}

/// The panel's surface, for the length of one paint.
pub struct Canvas {
    hdc: HDC,
    /// All of the panel, not the part that needs repainting: sizing content
    /// to that would shift it every time something passed over the window.
    pub area: RECT,
}

impl Canvas {
    pub fn fill(&self, color: COLORREF) {
        // SAFETY: the brush is ours and deleted right after its one use; hdc
        // is live for as long as self is.
        unsafe {
            let brush = CreateSolidBrush(color);
            let _ = FillRect(self.hdc, &self.area, brush);
            let _ = DeleteObject(brush.into());
        }
    }

    pub fn draw(&self, line: Line) {
        // DrawTextW may modify the buffer for the ellipsis case, so it gets
        // a scratch copy.
        let mut text = line.text.to_vec();
        let mut rect = line.rect;
        let mut format = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
        if line.ellipsis {
            format |= DT_END_ELLIPSIS;
        }
        with_font(self.hdc, line.font_height, || {
            // SAFETY: hdc is live for as long as self is; text and rect are
            // live locals.
            unsafe {
                let _ = SetBkMode(self.hdc, TRANSPARENT);
                let _ = SetTextColor(self.hdc, line.color);
                let _ = DrawTextW(self.hdc, &mut text, &mut rect, format);
            }
        });
    }
}

/// Runs `body` with the panels' font selected into `hdc`, which must be
/// live, and puts the previous font back.
fn with_font(hdc: HDC, height: i32, body: impl FnOnce()) {
    let font = panel_font(height);
    // SAFETY: the caller's hdc is live and the font was just created.
    let previous = unsafe { SelectObject(hdc, font.into()) };
    body();
    // SAFETY: deselected first, so nothing uses the font when it goes.
    unsafe {
        SelectObject(hdc, previous);
        let _ = DeleteObject(font.into());
    }
}

/// Falls back via GDI font substitution if the face is missing. The caller
/// deletes it.
fn panel_font(height: i32) -> HFONT {
    let mut font_spec = LOGFONTW {
        lfHeight: height,
        lfWeight: crate::theme::OVERLAY_FONT_WEIGHT,
        ..Default::default()
    };
    crate::wide::copy_face_name(&mut font_spec.lfFaceName, crate::theme::OVERLAY_FONT_FACE);
    // SAFETY: font_spec is a live, fully initialized local.
    unsafe { CreateFontIndirectW(&font_spec) }
}

unsafe extern "system" fn wndproc<P: Panel>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint::<P>(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            P::on_timer(Handle(hwnd), wparam.0);
            LRESULT(0)
        }
        // SAFETY: forwarding unchanged arguments as the contract requires.
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn paint<P: Panel>(hwnd: HWND) {
    let mut session = PAINTSTRUCT::default();
    // SAFETY: hwnd is the window being painted; session is a live local.
    let hdc = unsafe { BeginPaint(hwnd, &mut session) };
    if hdc.is_invalid() {
        return;
    }
    let mut area = RECT::default();
    // SAFETY: hwnd as above; area is a live local.
    let _ = unsafe { GetClientRect(hwnd, &mut area) };
    P::paint(&Canvas { hdc, area });
    // SAFETY: closes the session opened above; the canvas is gone.
    let _ = unsafe { EndPaint(hwnd, &session) };
}
