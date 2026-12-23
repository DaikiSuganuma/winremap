//! gpui feasibility probe for WinRemap.
//!
//! Mirrors the shape of WinRemap's GUI: the main thread is NOT the GUI thread
//! (in WinRemap it runs the keyboard hook's message loop), the GUI starts with
//! zero windows, and windows are opened/closed on request from another thread.
//!
//! Driven from outside by dropping a one-line `cmd.txt` next to the exe's cwd:
//!   settings | log | close-settings | close-log | quit
//! Everything observable is appended to `probe.log`.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::io::Write as _;
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, QuitMode, SharedString, TitlebarOptions, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, size, uniform_list,
};
use gpui_component::{
    Root,
    button::Button,
    checkbox::Checkbox,
    input::{Input, InputState},
    select::{Select, SelectState},
    slider::{Slider, SliderState},
};

fn log(line: &str) {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let t = START.get_or_init(Instant::now).elapsed().as_millis();
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("probe.log")
    {
        let _ = writeln!(f, "{t:>6}ms [{:?}] {line}", std::thread::current().id());
    }
}

/// Routes gpui's own `log` output into probe.log, so the record shows which
/// adapter and Direct3D feature level the renderer ended up on — the thing to
/// read after a run inside a VM.
struct FileLogger;

impl log::Log for FileLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }
    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            log(&format!("gpui {}: {}", record.level(), record.args()));
        }
    }
    fn flush(&self) {}
}

struct Settings {
    enabled: bool,
    name: Entity<InputState>,
    layout: Entity<SelectState<Vec<SharedString>>>,
    delay: Entity<SliderState>,
    clicks: u32,
}

impl Settings {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("設定名を入力")
                .default_value("日本語キーボード")
        });
        let items: Vec<SharedString> = vec!["自動".into(), "JIS (106/109)".into(), "US (101/104)".into()];
        let layout = cx.new(|cx| SelectState::new(items, None, window, cx));
        let delay = cx.new(|_| SliderState::new().min(0.).max(15.).step(1.).default_value(5.));
        Self { enabled: true, name, layout, delay, clicks: 0 }
    }
}

impl Render for Settings {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .child(gpui::text!("WinRemap 設定 — 変換ルール一覧（日本語表示の確認）"))
            .child(
                Checkbox::new("enabled")
                    .label("キー変換を有効にする")
                    .checked(self.enabled)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.enabled = *checked;
                        log(&format!("checkbox -> {checked}"));
                        cx.notify();
                    })),
            )
            .child(Input::new(&self.name))
            .child(Select::new(&self.layout).placeholder("キーボード配列").accessibility_label("キーボード配列").accessibility_id("layout"))
            .child(Slider::new(&self.delay).accessibility_label("マクロの遅延").accessibility_id("macro-delay"))
            .child(
                Button::new("reload")
                    .label(SharedString::from(format!("再読み込み ({})", self.clicks)))
                    .tooltip("設定ファイルを読み直します")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.clicks += 1;
                        log(&format!(
                            "button clicked {} / input = {:?}",
                            this.clicks,
                            this.name.read(cx).value()
                        ));
                        cx.notify();
                    })),
            )
    }
}

struct LogView;

impl Render for LogView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p_2().child(
            uniform_list("lines", 10_000, |range, _window, _cx| {
                range
                    .map(|i| {
                        div()
                            .id(("line", i))
                            .role(gpui::Role::ListItem)
                            .child(gpui::text!(format!("{i:05}  [変換] 無変換 → Ctrl  (行 {i})")))
                    })
                    .collect()
            })
            .h_full(),
        )
    }
}

#[derive(Default)]
struct Windows {
    settings: Option<AnyWindowHandle>,
    log: Option<AnyWindowHandle>,
}

fn options(title: &str, w: f32, h: f32, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(w), px(h)),
            cx,
        ))),
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_owned().into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

type Shared = std::rc::Rc<std::cell::RefCell<Windows>>;

fn handle(cmd: &str, shared: &Shared, cx: &mut App) {
    log(&format!("command: {cmd}"));
    match cmd {
        "settings" => {
            let open = shared.borrow().settings;
            if let Some(h) = open {
                let _ = h.update(cx, |_, window, _| window.activate_window());
                return;
            }
            let started = Instant::now();
            let opts = options("WinRemap 設定", 720., 480., cx);
            let task = cx.open_window(opts, |window, cx| {
                // Stands in for the unsaved-draft prompt: the first close is
                // refused, the second goes through.
                let refused = std::cell::Cell::new(false);
                window.on_window_should_close(cx, move |_, _| {
                    let allow = refused.replace(true);
                    log(&format!("settings should_close -> {allow}"));
                    allow
                });
                let view = cx.new(|cx| Settings::new(window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            });
            let shared = shared.clone();
            cx.spawn(async move |_| match task.await {
                Ok(h) => {
                    shared.borrow_mut().settings = Some(h.into());
                    log(&format!("settings opened in {}ms", started.elapsed().as_millis()));
                }
                Err(e) => log(&format!("settings open FAILED: {e:#}")),
            })
            .detach();
        }
        "log" => {
            if shared.borrow().log.is_some() {
                return;
            }
            let opts = options("WinRemap ログ", 640., 400., cx);
            let task = cx.open_window(opts, |window, cx| {
                let view = cx.new(|_| LogView);
                cx.new(|cx| Root::new(view, window, cx))
            });
            let shared = shared.clone();
            cx.spawn(async move |_| match task.await {
                Ok(h) => {
                    shared.borrow_mut().log = Some(h.into());
                    log("log opened");
                }
                Err(e) => log(&format!("log open FAILED: {e:#}")),
            })
            .detach();
        }
        "close-settings" => {
            let open = shared.borrow_mut().settings.take();
            if let Some(h) = open {
                let _ = h.update(cx, |_, window, _| window.remove_window());
            }
        }
        "close-log" => {
            let open = shared.borrow_mut().log.take();
            if let Some(h) = open {
                let _ = h.update(cx, |_, window, _| window.remove_window());
            }
        }
        "quit" => cx.quit(),
        other => log(&format!("unknown command {other:?}")),
    }
}

fn run_gui(mut commands: mpsc::UnboundedReceiver<String>) {
    log("gui thread: starting gpui");
    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            log("gui thread: app running, zero windows");
            let windows = std::rc::Rc::new(std::cell::RefCell::new(Windows::default()));
            cx.on_window_closed({
                let windows = windows.clone();
                move |_cx, id| {
                    let mut w = windows.borrow_mut();
                    if w.settings.is_some_and(|h| h.window_id() == id) {
                        w.settings = None;
                        log("settings closed");
                    }
                    if w.log.is_some_and(|h| h.window_id() == id) {
                        w.log = None;
                        log("log closed");
                    }
                }
            })
            .detach();
            cx.spawn(async move |cx| {
                // No timer: the task parks until another thread sends, which is
                // what lets the GUI thread sleep with every window closed.
                while let Some(cmd) = commands.next().await {
                    cx.update(|cx| handle(&cmd, &windows, cx));
                }
            })
            .detach();
        });
    log("gui thread: gpui returned");
}

fn main() {
    let _ = std::fs::remove_file("probe.log");
    let _ = std::fs::remove_file("cmd.txt");
    std::panic::set_hook(Box::new(|info| log(&format!("PANIC: {info}"))));
    let _ = log::set_logger(&FileLogger).map(|()| log::set_max_level(log::LevelFilter::Info));
    log("main thread: start");
    let (tx, rx) = mpsc::unbounded::<String>();
    // WinRemap keeps the main thread for the hook's message loop, so the GUI
    // must be able to live elsewhere.
    let gui = std::thread::Builder::new()
        .name("probe-gui".into())
        .spawn(move || run_gui(rx))
        .expect("spawn gui thread");

    loop {
        std::thread::sleep(Duration::from_millis(100));
        if gui.is_finished() {
            break;
        }
        if let Ok(text) = std::fs::read_to_string("cmd.txt") {
            let _ = std::fs::remove_file("cmd.txt");
            let cmd = text.trim().to_owned();
            let quit = cmd == "quit";
            let _ = tx.unbounded_send(cmd);
            if quit {
                let _ = gui.join();
                break;
            }
        }
    }
    log("main thread: exit");
}
