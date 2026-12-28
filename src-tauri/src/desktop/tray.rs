use super::*;
use tauri::{
    WebviewWindowBuilder, WindowEvent,
    image::Image,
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
        .visible(!isolated())
        .focused(!isolated());
    if let Some(dir) = std::env::var_os("AGENTDECK_P0_WEBVIEW") {
        builder = builder.data_directory(dir.into())
    }
    if popover {
        builder = builder
            .inner_size(380., 480.)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .center()
    }
    let window = builder.build()?;
    if popover {
        let w = window.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Focused(false))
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
fn toggle(app: &AppHandle) -> tauri::Result<()> {
    if let Some(w) = app.get_webview_window("popover") {
        w.destroy()
    } else {
        build(app, true, None)
    }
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
    let mut rgba = vec![0; 32 * 32 * 4];
    for y in 2..30 {
        for x in 2..30 {
            let i = 4 * (32 * y + x);
            let bar = (8..24).contains(&x) && matches!(y,8..=10|14..=16|20..=22);
            rgba[i..i + 4].copy_from_slice(if bar {
                &[255, 255, 255, 255]
            } else {
                &[44, 70, 96, 255]
            });
        }
    }
    TrayIconBuilder::new()
        .icon(Image::new_owned(rgba, 32, 32))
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
                    if let Err(e) = toggle(&h) {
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
