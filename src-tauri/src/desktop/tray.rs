use super::*;
use tauri::{
    Emitter, WebviewWindowBuilder, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub(super) enum Language {
    #[default]
    Zh,
    En,
}
impl Language {
    pub(super) fn parse(value: &str) -> Result<Self, DesktopError> {
        match value {
            "zh" => Ok(Self::Zh),
            "en" => Ok(Self::En),
            _ => Err(DesktopError::InvalidLanguage),
        }
    }
    fn items(self, paused: bool) -> [(&'static str, &'static str); 5] {
        let labels = match self {
            Self::Zh => [
                "打开",
                "刷新",
                if paused {
                    "恢复采集"
                } else {
                    "暂停采集"
                },
                "设置",
                "退出",
            ],
            Self::En => [
                "Open",
                "Refresh",
                if paused {
                    "Resume collection"
                } else {
                    "Pause collection"
                },
                "Settings",
                "Quit",
            ],
        };
        let ids = ["open", "refresh", "pause", "settings", "exit"];
        std::array::from_fn(|i| (ids[i], labels[i]))
    }
}
pub(super) type Items = Vec<MenuItem<tauri::Wry>>;
pub(super) fn relabel(items: &Items, language: Language, paused: bool) -> tauri::Result<()> {
    for (item, (_, label)) in items.iter().zip(language.items(paused)) {
        item.set_text(label)?
    }
    Ok(())
}
fn build(app: &AppHandle, popover: bool, route: Option<String>) -> tauri::Result<()> {
    let mut config = app.config().app.windows[0].clone();
    if popover {
        config.label = "popover".into()
    }
    if let Some(route) = route {
        config.url = tauri::WebviewUrl::App(format!("index.html#/{route}").into())
    }
    let mut builder = WebviewWindowBuilder::from_config(app, &config)?
        .visible(!popover && !isolated())
        .focused(!popover && !isolated());
    if let Some(dir) = std::env::var_os("AGENTDECK_P0_WEBVIEW") {
        builder = builder.data_directory(dir.into())
    }
    if popover {
        builder = builder
            .title("AgentDeck · Monitor")
            .inner_size(380., 548.)
            .transparent(true)
            .shadow(false)
            .maximizable(false)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
    }
    let window = builder.build()?;
    if popover {
        let w = window.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Focused(false))
                && !w.state::<Desktop>().pinned.load(Ordering::Relaxed)
                && let Err(e) = w.destroy()
            {
                eprintln!("popover close: {e}")
            }
        });
    }
    Ok(())
}
pub fn open(app: &AppHandle, route: Option<String>) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("main") {
        if !isolated() {
            w.show()?;
            w.unminimize()?;
            w.set_focus()?
        }
        if let Some(route) = route {
            DesktopAction { route }.emit(app)?
        }
        Ok(())
    } else {
        build(app, false, route)
    }
}
pub(super) fn panel(app: &AppHandle, pin: bool) -> tauri::Result<()> {
    let state = app.state::<Desktop>();
    if let Some(w) = app.get_webview_window("popover") {
        if !pin && !state.pinned.load(Ordering::Relaxed) {
            return w.destroy();
        }
        state.pinned.store(true, Ordering::Relaxed);
        w.emit("panel-expand", ())?;
        if !isolated() {
            w.set_focus()?
        }
        return Ok(());
    }
    state.pinned.store(pin, Ordering::Relaxed);
    build(app, true, None)
}

// WebView2 zoom and the Windows desktop scale can differ. Keep the full
// rectangle in the work area, including after expanding a dragged mini bar.
fn fit(origin: i32, extent: u32, desired: i32, size: u32) -> i32 {
    desired.clamp(origin, origin + extent.saturating_sub(size) as i32)
}
pub fn configure_panel(
    window: tauri::WebviewWindow,
    pinned: Option<bool>,
    mini: bool,
    scale: f64,
) -> Result<bool, DesktopError> {
    if window.label() != "popover" || !scale.is_finite() || scale <= 0. || scale > 10. {
        return Err(DesktopError::InvalidQuery);
    }
    let state = window.state::<Desktop>();
    let pin = pinned.unwrap_or_else(|| state.pinned.load(Ordering::Relaxed));
    let initial = pinned.is_none();
    let screen = if initial {
        let mouse = window.cursor_position()?;
        window.monitor_from_point(mouse.x, mouse.y)?
    } else {
        window.current_monitor()?
    }
    .ok_or(DesktopError::Window)?;
    let area = screen.work_area();
    let px = |n: f64| (n * scale).round() as u32;
    let width = px(380.).min(area.size.width);
    let height = px(if pin && mini { 44. } else { 548. }).min(area.size.height);
    let old = window.outer_position()?;
    let old_size = window.outer_size()?;
    let dock = initial || !pin;
    let margin = px(12.) as i32;
    let right = area.position.x + area.size.width as i32;
    let bottom = area.position.y + area.size.height as i32;
    let x = if dock {
        right - width as i32 - margin
    } else {
        old.x
    };
    let y = if dock {
        bottom - height as i32 - margin
    } else if old.y + old_size.height as i32 >= bottom - margin - 1 {
        old.y + old_size.height as i32 - height as i32
    } else {
        old.y
    };
    window.set_size(tauri::PhysicalSize::new(width, height))?;
    window.set_position(tauri::PhysicalPosition::new(
        fit(area.position.x, area.size.width, x, width),
        fit(area.position.y, area.size.height, y, height),
    ))?;
    state.pinned.store(pin, Ordering::Relaxed);
    if initial && !isolated() {
        window.show()?;
        window.set_focus()?
    }
    Ok(pin)
}

#[test]
fn panel_stays_inside_secondary_desktop() {
    assert_eq!(fit(-1920, 1920, -70, 380), -380);
    assert_eq!(fit(0, 1040, 980, 548), 492);
    assert_eq!(fit(32, 480, 5, 480), 32);
    assert_eq!(fit(-100, 1080, 400, 44), 400);
}

fn action(app: &AppHandle, id: &str) -> Result<(), DesktopError> {
    match id {
        "open" | "settings" => {
            let h = app.clone();
            let route = (id == "settings").then(|| "settings".to_string());
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(e) = open(&h, route) {
                    eprintln!("open main: {e}")
                }
            });
            Ok(())
        }
        "pause" => {
            let paused = app.state::<Desktop>().activity.lock().unwrap().paused;
            pause(app, !paused).map(|_| ())
        }
        "refresh" => {
            let h = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(e) = refresh(&h, true, true, "tray".into(), false) {
                    eprintln!("tray refresh: {e:?}")
                }
            });
            Ok(())
        }
        "exit" => {
            app.exit(0);
            Ok(())
        }
        _ => Err(DesktopError::InvalidQuery),
    }
}
pub fn install(app: &AppHandle, paused: bool) -> tauri::Result<Items> {
    let menu = Menu::new(app)?;
    let mut entries = Vec::new();
    for (id, label) in Language::default().items(paused) {
        let item = MenuItem::with_id(app, id, label, true, None::<&str>)?;
        menu.append(&item)?;
        entries.push(item);
    }
    let icon = app.default_window_icon().expect("bundled AgentDeck icon");
    TrayIconBuilder::new()
        .icon(icon.clone())
        .tooltip("AgentDeck")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            if let Err(e) = action(app, event.id.as_ref()) {
                eprintln!("tray action: {e:?}")
            }
        })
        .on_tray_icon_event(|tray, event| {
            if matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                let h = tray.app_handle().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    if let Err(e) = panel(&h, false) {
                        eprintln!("popover: {e}")
                    }
                });
            }
        })
        .build(app)?;
    Ok(entries)
}
#[test]
fn menu_mapping() {
    assert_eq!(
        Language::Zh.items(false).map(|e| e.0),
        ["open", "refresh", "pause", "settings", "exit"]
    );
    assert_eq!(Language::Zh.items(false)[2].1, "暂停采集");
    assert_eq!(Language::Zh.items(true)[2].1, "恢复采集");
    assert_eq!(
        Language::parse("en").unwrap().items(false).map(|e| e.1),
        ["Open", "Refresh", "Pause collection", "Settings", "Quit"]
    );
    assert_eq!(Language::En.items(true)[2].1, "Resume collection");
    assert_eq!(
        Language::parse("zh").unwrap().items(false).map(|e| e.1),
        ["打开", "刷新", "暂停采集", "设置", "退出"]
    );
    assert!(matches!(
        Language::parse("fr"),
        Err(DesktopError::InvalidLanguage)
    ));
}
