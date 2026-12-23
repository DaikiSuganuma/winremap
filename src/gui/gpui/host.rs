//! gpui's loop on the GUI thread, and the two windows it opens (ADR 0089).
//!
//! * **No host window.** gpui keeps running with zero windows
//!   (`QuitMode::Explicit`), so nothing has to exist merely to own the loop.
//! * **Windows follow flags.** `gui/mod.rs` and `gui/log.rs` say which
//!   windows are wanted; [`wake`] asks this thread to bring the screen in
//!   line with them. Nothing here decides that a window should exist.
//! * **Nothing polls.** With every window closed the thread is parked on the
//!   wake channel, and gpui's own per-frame thread is stopped ([`rest`],
//!   ADR 0095).
//!
//! No `unsafe` in this file (invariant 3).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use futures_channel::mpsc;
use futures_util::StreamExt as _;
use gpui::{
    AnyWindowHandle, App, Bounds, GraphicalEnvironment, Pixels, QuitMode, Size, TitlebarOptions,
    WindowBounds, WindowOptions, WindowingRequest, prelude::*, px, size,
};

use gpui_component::{Root, Theme};

use super::log_window::LogWindow;
use super::settings::SettingsWindow;
use crate::gui::{CONFIG_OPEN, FOCUS_CONFIG, log, win32};
use crate::i18n;
use crate::theme;

/// The sending half of the wake channel while the loop runs.
static WAKE: Mutex<Option<mpsc::UnboundedSender<()>>> = Mutex::new(None);

/// Asks the running loop to bring its windows in line with what is wanted.
/// Nothing happens when no loop runs.
pub(in crate::gui) fn wake() {
    if let Ok(wake) = WAKE.lock()
        && let Some(sender) = wake.as_ref()
    {
        // An error means the loop is gone, and then there is nobody to wake.
        let _ = sender.unbounded_send(());
    }
}

/// Which of the two windows this thread has on screen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Which {
    Config,
    Log,
}

/// The windows this thread has open. Only ever touched on the GUI thread.
///
/// gpui calls back into the app re-entrantly — removing a window runs the
/// `on_window_closed` observer before `remove_window` returns — so a borrow
/// of this is never held across a call into gpui. Every access below is a
/// one-line read or write.
#[derive(Default)]
struct Open {
    config: Option<AnyWindowHandle>,
    log: Option<AnyWindowHandle>,
}

impl Open {
    fn slot(&mut self, which: Which) -> &mut Option<AnyWindowHandle> {
        match which {
            Which::Config => &mut self.config,
            Which::Log => &mut self.log,
        }
    }
}

type Shared = Rc<RefCell<Open>>;

/// Runs gpui's loop on the calling thread. Returns only if the loop ended,
/// which nothing asks it to do.
pub(in crate::gui) fn run_loop() {
    let (sender, mut wakes) = mpsc::unbounded::<()>();
    if let Ok(mut wake) = WAKE.lock() {
        *wake = Some(sender);
    }

    gpui_platform::application()
        // gpui-component's widgets draw their own marks from these — without
        // them a ticked check box is a filled square with no tick in it.
        .with_assets(gpui_kit_assets::Assets)
        // Closing the last window must not end the loop: it could never be
        // started again in this process (ADR 0032).
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            // Registers the widgets' theme and key bindings (ADR 0092).
            gpui_component::init(cx);
            let open = Shared::default();

            // The title bar's close button, Alt+F4 — every way a window goes
            // away that did not start from our own flags.
            cx.on_window_closed({
                let open = open.clone();
                move |_cx, id| {
                    for which in [Which::Config, Which::Log] {
                        let ours = open
                            .borrow_mut()
                            .slot(which)
                            .is_some_and(|w| w.window_id() == id);
                        if ours {
                            *open.borrow_mut().slot(which) = None;
                            closed_by_user(which);
                        }
                    }
                    // `rest` has to wait until gpui is done removing the
                    // window, so it runs from the wake rather than here.
                    wake();
                }
            })
            .detach();

            // The request that started this thread was made before the
            // channel existed, so it is not in the channel.
            reconcile(&open, cx);

            cx.spawn(async move |cx| {
                while wakes.next().await.is_some() {
                    cx.update(|cx| reconcile(&open, cx));
                }
            })
            .detach();
        });

    if let Ok(mut wake) = WAKE.lock() {
        *wake = None;
    }
}

/// Records a close the user made.
fn closed_by_user(which: Which) {
    match which {
        Which::Config => {
            // `swap`: when the close came from `hide_config`, that already
            // cleared the flag and wrote the line.
            if CONFIG_OPEN.swap(false, Ordering::SeqCst) {
                log::action(&i18n::action_closed(i18n::t().config_window_title));
            }
        }
        Which::Log => log::on_closed(),
    }
}

/// Opens, raises or removes windows until the screen matches the flags.
fn reconcile(open: &Shared, cx: &mut App) {
    let wanted = [
        (
            Which::Config,
            CONFIG_OPEN.load(Ordering::SeqCst),
            FOCUS_CONFIG.swap(false, Ordering::SeqCst),
        ),
        (Which::Log, log::is_open(), log::take_focus_request()),
    ];
    for (which, wanted, raise) in wanted {
        let current = *open.borrow_mut().slot(which);
        match (wanted, current) {
            (true, None) => open_window(which, open, cx),
            (true, Some(window)) if raise => {
                let _ = window.update(cx, |_, window, _| window.activate_window());
            }
            (false, Some(window)) => {
                *open.borrow_mut().slot(which) = None;
                let _ = window.update(cx, |_, window, _| window.remove_window());
            }
            _ => {}
        }
    }
    rest(open, cx);
}

/// Stops what gpui keeps running for windows once there are none.
///
/// Its vsync thread wakes on every frame of the display for as long as the
/// platform is "windowed", with or without a window: 1% of a core, for ever,
/// in a program that spends its life with both windows closed (ADR 0095).
/// Headless is gpui's name for the state without that thread and without the
/// GPU session; [`open_window`] leaves it again.
fn rest(open: &Shared, cx: &mut App) {
    let wanted = CONFIG_OPEN.load(Ordering::SeqCst) || log::is_open();
    let on_screen = [Which::Config, Which::Log]
        .into_iter()
        .any(|which| open.borrow_mut().slot(which).is_some());
    if wanted || on_screen || cx.graphical_environment().is_none() {
        return;
    }
    // Refused while gpui still counts a window. Nothing is lost: closing that
    // window wakes this thread again.
    cx.request_windowing(WindowingRequest::Headless).detach();
}

fn open_window(which: Which, open: &Shared, cx: &mut App) {
    if cx.graphical_environment().is_none() {
        // Applied before this returns on Windows. If the GPU cannot be had,
        // opening the window below fails and says so.
        cx.request_windowing(WindowingRequest::Windowed(GraphicalEnvironment::detect()))
            .detach();
    }
    let texts = i18n::t();
    let (title, [width, height]) = match which {
        Which::Config => (texts.config_window_title, theme::CONFIG_WINDOW),
        Which::Log => (texts.log_window_title, theme::LOG_WINDOW),
    };
    let options = WindowOptions {
        // Centred every time: the size and position are not remembered
        // (owner decision 2026-07-21).
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            fit_to_screen(size(px(width), px(height)), cx),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let opening = cx.open_window(options, move |window, cx| {
        // Light or dark with the system, now and when the setting changes
        // while the window is up.
        Theme::sync_system_appearance(Some(window), cx);
        window
            .observe_window_appearance(|window, cx| {
                Theme::sync_system_appearance(Some(window), cx);
            })
            .detach();
        let content: gpui::AnyView = match which {
            Which::Config => cx.new(|cx| SettingsWindow::new(window, cx)).into(),
            Which::Log => cx.new(LogWindow::new).into(),
        };
        // Every gpui-component window is rooted in one of these: it is where
        // the widgets' tooltips and popups are drawn.
        cx.new(|cx| Root::new(content, window, cx))
    });
    let open = open.clone();
    cx.spawn(async move |cx| match opening.await {
        Ok(window) => {
            *open.borrow_mut().slot(which) = Some(window.into());
            // gpui sets no window icon; this puts the exe's own on every
            // window of this thread, both sizes (ADR 0038).
            win32::set_window_icons();
            cx.update(|cx| {
                let _ = window.update(cx, |_, window, _| window.activate_window());
                // A close asked for while the window was still opening found
                // nothing to remove.
                reconcile(&open, cx);
            });
        }
        Err(e) => {
            // Without this the flag would say "open" for a window that does
            // not exist, and the menu item would do nothing from then on.
            closed_by_user(which);
            crate::notify::error(&i18n::gui_failed(&format!("{e:#}")));
        }
    })
    .detach();
}

/// The wanted size, or as much of it as the primary display has room for. A
/// window taller than a small screen would otherwise be centred with its
/// title bar above the top edge, where it cannot be reached to move it.
fn fit_to_screen(wanted: Size<Pixels>, cx: &App) -> Size<Pixels> {
    let Some(display) = cx.primary_display() else {
        return wanted;
    };
    let room = display.bounds().size;
    let margin = px(theme::SCREEN_MARGIN);
    size(
        wanted.width.min(room.width - margin),
        wanted.height.min(room.height - margin),
    )
}
