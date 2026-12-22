//! The egui half of the GUI thread: eframe's loop, the invisible host that
//! owns it, and the two windows it declares (ADR 0035, ADR 0037).
//!
//! Split out of `gui/mod.rs` so that what is egui's sits in one file while
//! the windows move to gpui (ADR 0089). `mod.rs` keeps what any toolkit needs:
//! which windows are wanted, and the thread they live on.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui;

use super::{
    CONFIG_OPEN, FOCUS_CONFIG, active_config_path, config_window, log, state, watch, win32,
};
use crate::i18n;
use crate::theme;

/// Repaint cadence for the invisible host while a window is up. It only has to
/// keep the children declared, so it can be slower than they are.
const HOST_POLL_INTERVAL: Duration = Duration::from_millis(200);

/// Asks the running loop for a frame, so a pending open is handled now rather
/// than at the next poll.
pub(super) fn wake() {
    state::wake_gui();
}
/// Runs eframe's loop on the calling thread. Returns only if the loop failed
/// to start or died.
pub(super) fn run_loop() {
    // The host window. eframe shows it after its first frame no matter what
    // (egui PR #2279), so it is built to be harmless when shown: one pixel,
    // no decorations, no taskbar button, parked far off-screen (ADR 0037).
    let host = egui::ViewportBuilder::default()
        .with_title("winremap")
        .with_inner_size(theme::HOST_WINDOW)
        .with_position(theme::HOST_POSITION)
        .with_decorations(false)
        .with_taskbar(false)
        .with_visible(false);

    let options = eframe::NativeOptions {
        viewport: host,
        // winit refuses a non-main-thread event loop unless asked; this is
        // what keeps the hook's message loop on the main thread untouched.
        // `winit` is a direct dependency only for this trait; it must stay
        // pinned to the version eframe uses, or the extension no longer
        // applies to eframe's builder (a compile error, not a silent bug).
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        })),
        ..Default::default()
    };

    let result = eframe::run_native(
        "winremap-gui",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            // Underlined IME preedit instead of egui's Windows default, which
            // draws it as a plain selection (ADR 0034).
            cc.egui_ctx.all_styles_mut(|style| {
                style.visuals.ime_composition.legacy_visuals = false;
                // egui's default is 6x2, which gives a button barely taller
                // than its text. These are clicked with a mouse, not aimed at
                // with a controller, but a comfortable target still helps.
                style.spacing.button_padding = egui::vec2(
                    theme::BUTTON_PADDING + theme::BUTTON_SIDE_PADDING,
                    theme::BUTTON_PADDING,
                );
            });
            state::set_wake_context(Some(cc.egui_ctx.clone()));
            Ok(Box::<HostApp>::default())
        }),
    );
    if let Err(e) = result {
        crate::notify::error(&i18n::gui_failed(&e.to_string()));
    }

    // The loop is gone; nothing is left to wake.
    state::set_wake_context(None);
}

/// egui ships no CJK glyphs, so Japanese text would render as boxes. Borrow a
/// face from the system rather than embedding megabytes of font in the exe; if
/// none of the candidates exist the GUI still works, just without Japanese
/// glyphs.
fn install_fonts(ctx: &egui::Context) {
    // Ordered by how likely they are to be present and readable at small
    // sizes. `.ttc` files are collections, hence the face index.
    const CANDIDATES: &[(&str, u32)] = &[
        (r"C:\Windows\Fonts\meiryo.ttc", 0),
        (r"C:\Windows\Fonts\YuGothM.ttc", 0),
        (r"C:\Windows\Fonts\YuGothR.ttc", 0),
        (r"C:\Windows\Fonts\msgothic.ttc", 0),
    ];
    let Some((bytes, index)) = CANDIDATES
        .iter()
        .find_map(|&(path, index)| std::fs::read(path).ok().map(|bytes| (bytes, index)))
    else {
        return;
    };

    let mut fonts = egui::FontDefinitions::default();
    let mut data = egui::FontData::from_owned(bytes);
    data.index = index;
    fonts.font_data.insert("system_jp".to_owned(), data.into());
    // Appended, not prepended: egui's own font keeps its tuned Latin shapes
    // and the system face fills in the glyphs it lacks.
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .push("system_jp".to_owned());
    }
    ctx.set_fonts(fonts);
}

/// Owns nothing on screen: it declares the real windows and keeps them alive.
struct HostApp {
    /// Behind a lock because a deferred viewport's callback must be `Fn` and
    /// outlive the frame that declared it.
    config: Arc<Mutex<config_window::ConfigWindow>>,
    /// Which windows were up last frame, so icons are re-applied when one
    /// appears rather than on every frame.
    windows_shown: (bool, bool),
    /// Frames left to re-apply icons and re-hide the host. Both have to
    /// outlast the frame that asked for the window, because the window itself
    /// only exists from the next one.
    settle_frames: u8,
}

impl Default for HostApp {
    fn default() -> Self {
        Self {
            config: Arc::default(),
            windows_shown: (false, false),
            // Non-zero so the host is hidden right after eframe reveals it.
            settle_frames: SETTLE_FRAMES,
        }
    }
}

/// How many frames a window change keeps `set_window_icons` running.
const SETTLE_FRAMES: u8 = 3;

impl eframe::App for HostApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // The folder watch follows the settings window (ADR 0051): here on
        // the host frame, because this runs whether or not that window is —
        // which is exactly when a close has to release the watch.
        let config_open = CONFIG_OPEN.load(Ordering::Relaxed);
        let path = active_config_path();
        watch::sync(config_open, path.parent(), &ctx);

        show_config_viewport(&ctx, &self.config);
        log::show_viewport(&ctx);

        let shown = (CONFIG_OPEN.load(Ordering::Relaxed), log::is_open());
        if shown != self.windows_shown {
            self.windows_shown = shown;
            self.settle_frames = SETTLE_FRAMES;
        }
        if self.settle_frames > 0 {
            self.settle_frames -= 1;
            // egui only ever sets ICON_SMALL, so the icons are put on the
            // windows directly (ADR 0038). Cheap, and re-setting is a no-op.
            win32::set_window_icons();
            // eframe reveals the host after its first frame (ADR 0037). It is
            // off-screen and has no taskbar button, but a visible window still
            // shows up in Task Manager's window list, so hide it again.
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.request_repaint();
        }

        // A deferred viewport only survives while its parent keeps declaring
        // it, so the host has to keep painting while any window is up — which
        // eframe supports for hidden windows (ADR 0035). With everything
        // closed nothing is scheduled and the thread sleeps.
        if CONFIG_OPEN.load(Ordering::Relaxed) || log::is_open() {
            ctx.request_repaint_after(HOST_POLL_INTERVAL);
        }
    }
}

/// Declares the settings window for this frame. Not calling it is what closes
/// the window.
fn show_config_viewport(ctx: &egui::Context, state: &Arc<Mutex<config_window::ConfigWindow>>) {
    if !CONFIG_OPEN.load(Ordering::Relaxed) {
        return;
    }
    let builder = egui::ViewportBuilder::default()
        .with_title(i18n::t().config_window_title)
        .with_inner_size(theme::CONFIG_WINDOW);
    let state = state.clone();
    ctx.show_viewport_deferred(
        egui::ViewportId::from_hash_of("winremap-settings"),
        builder,
        move |ui, _class| {
            let ctx = ui.ctx().clone();
            if FOCUS_CONFIG.swap(false, Ordering::SeqCst) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
            // Closing a child viewport may destroy it: the event loop belongs
            // to the host, so nothing is lost (ADR 0037). An unsaved draft
            // intercepts the close and asks in the footer instead (v0.4
            // screen design §7.3).
            if ctx.input(|i| i.viewport().close_requested()) {
                let intercepted = state
                    .lock()
                    .map(|mut window| window.intercept_close())
                    .unwrap_or(false);
                if intercepted {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                } else {
                    CONFIG_OPEN.store(false, Ordering::SeqCst);
                    log::action(&i18n::action_closed(i18n::t().config_window_title));
                }
            }
            if let Ok(mut window) = state.lock() {
                window.ui(ui);
            }
        },
    );
}
