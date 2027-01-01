//! Official, digest-bound panel. Only the main webview may change grants.
use crate::{commands, desktop::DesktopError as Error, resources::digest};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{fs, sync::Mutex};
use tauri::{AppHandle, Manager, Webview};

const LABEL: &str = "news-panel";
#[cfg(feature = "news-panel")]
const PACKAGE: &str = include_str!("../../news.adext");
#[cfg(not(feature = "news-panel"))]
const PACKAGE: &str = "";

#[derive(Default)]
pub(crate) struct News(Mutex<Option<String>>);
impl News {
    pub(crate) fn invalidate(&self) {
        *self.0.lock().unwrap() = None;
    }
}

#[derive(Serialize, Type)]
pub(crate) struct NewsStatus {
    digest: String,
    enabled: bool,
}

#[derive(Deserialize, Type)]
pub(crate) struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

#[derive(Deserialize, Type)]
pub(crate) enum Action {
    Status,
    Grant,
    Revoke,
    Open(Bounds),
    Resize(Bounds),
    Close,
}

#[tauri::command]
pub(crate) async fn news_panel(
    app: AppHandle,
    webview: Webview,
    action: Action,
    version: String,
) -> Result<Option<NewsStatus>, Error> {
    if webview.label() != "main" {
        return Err(Error::Unsupported);
    }
    if !cfg!(feature = "news-panel") {
        return Ok(None);
    }
    tauri::async_runtime::spawn_blocking(move || control(&app, action, &version))
        .await
        .map_err(|_| Error::Window)?
}

fn control(app: &AppHandle, action: Action, version: &str) -> Result<Option<NewsStatus>, Error> {
    let digest = digest(PACKAGE.as_bytes());
    if !matches!(action, Action::Status) && digest != version {
        return Err(Error::Unsupported);
    }
    let root = commands::data_dir(app).map_err(|_| Error::Settings)?;
    let marker = root.join(format!("news-{digest}.enabled"));
    let state = app.state::<News>();
    let mut active = state.0.lock().unwrap();
    let mut enabled = marker.try_exists().map_err(|_| Error::Settings)?;
    if enabled {
        crate::backup::check(&marker).map_err(|_| Error::Settings)?;
    }
    match action {
        Action::Status => {}
        Action::Grant => {
            fs::File::create_new(marker).map_err(|_| Error::Settings)?;
            enabled = true;
        }
        Action::Close | Action::Revoke => {
            *active = None;
            if matches!(action, Action::Revoke) {
                fs::remove_file(marker).map_err(|_| Error::Settings)?;
                enabled = false;
            }
            if let Some(child) = app.get_webview(LABEL) {
                child.close()?
            }
        }
        Action::Open(bounds) if enabled => {
            if app.get_webview(LABEL).is_some() {
                return Err(Error::Busy);
            }
            #[cfg(feature = "news-panel")]
            {
                use ring::rand::{SecureRandom, SystemRandom};
                use tauri::{
                    WebviewUrl,
                    webview::{NewWindowResponse, PermissionResponse, WebviewBuilder},
                };
                let mut bytes = [0u8; 32];
                SystemRandom::new()
                    .fill(&mut bytes)
                    .map_err(|_| Error::Window)?;
                let token = crate::resources::digest(&bytes);
                let expected = if cfg!(feature = "custom-protocol") {
                    "http://tauri.localhost/news.html".to_owned()
                } else {
                    app.config()
                        .build
                        .dev_url
                        .as_ref()
                        .ok_or(Error::Window)?
                        .join("news.html")
                        .map_err(|_| Error::Window)?
                        .to_string()
                };
                let script = format!(
                    "if(self===top){{({})('{}')}}",
                    include_str!("news-shell.js"),
                    token
                );
                let builder = WebviewBuilder::new(LABEL, WebviewUrl::App("news.html".into()))
                    .initialization_script(script)
                    .disable_drag_drop_handler()
                    .on_navigation(move |url| url.as_str() == expected)
                    .on_new_window(|_, _| NewWindowResponse::Deny)
                    .on_permission_request(|_, _| PermissionResponse::Deny)
                    .on_download(|_, _| false);
                let parent = app.get_window("main").ok_or(Error::Window)?;
                let rect = rect(&parent, bounds)?;
                parent.add_child(builder, rect.position, rect.size)?;
                *active = Some(token);
            }
            #[cfg(not(feature = "news-panel"))]
            {
                let _ = bounds;
                return Err(Error::Unsupported);
            }
        }
        Action::Resize(bounds) if enabled && active.is_some() => {
            let parent = app.get_window("main").ok_or(Error::Window)?;
            app.get_webview(LABEL)
                .ok_or(Error::Window)?
                .set_bounds(rect(&parent, bounds)?)?;
        }
        _ => return Err(Error::Unsupported),
    }
    Ok(Some(NewsStatus { digest, enabled }))
}

fn rect(parent: &tauri::Window, b: Bounds) -> Result<tauri::Rect, Error> {
    let size = parent.inner_size()?;
    if b.x < 0
        || b.y < 0
        || b.width == 0
        || b.height == 0
        || b.x as u64 + b.width as u64 > size.width as u64 + 1
        || b.y as u64 + b.height as u64 > size.height as u64 + 1
    {
        return Err(Error::Window);
    }
    Ok(tauri::Rect {
        position: tauri::PhysicalPosition::new(b.x, b.y).into(),
        size: tauri::PhysicalSize::new(b.width, b.height).into(),
    })
}

fn source(key: &str) -> Result<(&'static str, &'static str), Error> {
    match key {
        "zhihu" => Ok(("api.zhihu.com", "/topstory/hot-list?limit=20")),
        "bilibili" => Ok((
            "api.bilibili.com",
            "/x/web-interface/ranking/v2?rid=0&type=all",
        )),
        "weibo" => Ok(("api.weibo.cn", "/2/guest/search/hot/word")),
        "baidu" => Ok(("top.baidu.com", "/api/board?platform=wise&tab=realtime")),
        "v2ex" => Ok(("www.v2ex.com", "/api/topics/hot.json")),
        "ithome" => Ok(("m.ithome.com", "/rankm/")),
        "github-trending" => Ok(("github.com", "/trending")),
        _ => Err(Error::Unsupported),
    }
}

#[tauri::command]
pub(crate) async fn news_request(
    app: AppHandle,
    webview: Webview,
    instance: String,
    op: String,
    value: String,
) -> Result<String, Error> {
    if webview.label() != LABEL {
        return Err(Error::Unsupported);
    }
    tauri::async_runtime::spawn_blocking(move || request(&app, &instance, &op, &value))
        .await
        .map_err(|_| Error::Window)?
}
fn request(app: &AppHandle, token: &str, op: &str, value: &str) -> Result<String, Error> {
    let state = app.state::<News>();
    let active = state.0.lock().unwrap();
    if active.as_deref() != Some(token) {
        return Err(Error::Unsupported);
    }
    let dir = commands::data_dir(app).map_err(|_| Error::Settings)?;
    let file = dir.join("news-snapshot.json");
    match op {
        "package" => Ok(PACKAGE.to_owned()),
        "load" => {
            if !file.try_exists().map_err(|_| Error::Settings)? {
                return Ok("null".into());
            }
            crate::backup::check(&file).map_err(|_| Error::Settings)?;
            if file.metadata().map_err(|_| Error::Settings)?.len() > 8 * 1024 * 1024 {
                return Err(Error::Settings);
            }
            fs::read_to_string(file).map_err(|_| Error::Settings)
        }
        "store" => {
            use std::io::Write;
            if value.len() > 8 * 1024 * 1024 {
                return Err(Error::Settings);
            }
            let temp = tempfile::NamedTempFile::new_in(dir).map_err(|_| Error::Settings)?;
            (&temp)
                .write_all(value.as_bytes())
                .map_err(|_| Error::Settings)?;
            temp.persist(file).map_err(|_| Error::Settings)?;
            Ok(String::new())
        }
        #[cfg(windows)]
        "original" | "website" => {
            use windows::{
                Win32::UI::{
                    Shell::ShellExecuteW,
                    WindowsAndMessaging::{
                        IDYES, MB_DEFBUTTON2, MB_YESNO, MessageBoxW, SW_SHOWNORMAL,
                    },
                },
                core::{HSTRING, w},
            };
            let url = if op == "website" {
                board_site(value)?.to_owned()
            } else {
                let (key, id): (String, String) =
                    serde_json::from_str(value).map_err(|_| Error::InvalidQuery)?;
                crate::backup::check(&file).map_err(|_| Error::Settings)?;
                let snapshot: serde_json::Value =
                    serde_json::from_reader(fs::File::open(file).map_err(|_| Error::Settings)?)
                        .map_err(|_| Error::Settings)?;
                let item = snapshot["boards"][&key]["items"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .chain(snapshot["saved"].as_array().into_iter().flatten())
                    .find(|item| item["source"] == key && item["id"] == id)
                    .ok_or(Error::InvalidQuery)?;
                let url = item["url"].as_str().ok_or(Error::InvalidQuery)?;
                if !original(&key, &id, url) {
                    return Err(Error::InvalidQuery);
                }
                url.to_owned()
            };
            drop(active);
            let parent = app.get_window("main").ok_or(Error::Window)?.hwnd()?;
            let prompt = HSTRING::from(format!("在默认浏览器打开？ / Open in browser?\n\n{url}"));
            if unsafe {
                MessageBoxW(
                    Some(parent),
                    &prompt,
                    w!("AgentDeck"),
                    MB_YESNO | MB_DEFBUTTON2,
                )
            } != IDYES
            {
                return Err(Error::Unsupported);
            }
            let current = state.0.lock().unwrap();
            if current.as_deref() != Some(token) {
                return Err(Error::Unsupported);
            }
            let result = unsafe {
                ShellExecuteW(
                    Some(parent),
                    w!("open"),
                    &HSTRING::from(url),
                    None,
                    None,
                    SW_SHOWNORMAL,
                )
            };
            if result.0 as isize <= 32 {
                return Err(Error::Window);
            }
            Ok("opened".into())
        }
        #[cfg(windows)]
        "read" => {
            let (host, path) = source(value)?;
            drop(active);
            let bytes = crate::https::Client::for_news(host)
                .and_then(|c| {
                    c.get(
                        path,
                        "Accept: application/json, text/html\r\n",
                        2 * 1024 * 1024,
                    )
                })
                .map_err(|err| match err {
                    crate::https::Error::Request(401 | 403 | 412) => Error::Unsupported,
                    crate::https::Error::Request(429) => Error::Busy,
                    _ => Error::Event,
                })?;
            if state.0.lock().unwrap().as_deref() != Some(token) {
                return Err(Error::Unsupported);
            }
            String::from_utf8(bytes).map_err(|_| Error::Event)
        }
        _ => Err(Error::Unsupported),
    }
}

fn board_site(key: &str) -> Result<&'static str, Error> {
    match key {
        "zhihu" => Ok("https://www.zhihu.com/hot"),
        "bilibili" => Ok("https://www.bilibili.com/v/popular/rank/all"),
        _ => Err(Error::Unsupported),
    }
}

fn original(key: &str, id: &str, url: &str) -> bool {
    let numeric = || !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    match key {
        "zhihu" => {
            numeric()
                && id.len() <= 20
                && !id.starts_with('0')
                && url == format!("https://www.zhihu.com/question/{id}")
        }
        "bilibili" => {
            id.len() == 12
                && id.starts_with("BV")
                && id.bytes().all(|b| b.is_ascii_alphanumeric())
                && url == format!("https://www.bilibili.com/video/{id}")
        }
        "weibo" | "baidu" => {
            if id.is_empty() || id.len() > 256 || id.chars().any(char::is_control) {
                return false;
            }
            let (base, param) = if key == "weibo" {
                ("https://s.weibo.com/weibo", "q")
            } else {
                ("https://www.baidu.com/s", "wd")
            };
            let mut expected = tauri::Url::parse(base).unwrap();
            expected.query_pairs_mut().append_pair(param, id);
            url == expected.as_str()
        }
        "v2ex" => numeric() && url == format!("https://www.v2ex.com/t/{id}"),
        "ithome" => {
            numeric()
                && (url == format!("https://m.ithome.com/html/{id}.htm")
                    || url
                        .strip_prefix("https://www.ithome.com/0/")
                        .and_then(|v| v.strip_suffix(".htm"))
                        .and_then(|v| v.split_once('/'))
                        .is_some_and(|(a, b)| {
                            !a.is_empty() && !b.is_empty() && format!("{a}{b}") == id
                        }))
        }
        "github-trending" => {
            id.split_once('/').is_some_and(|(owner, repo)| {
                !owner.is_empty()
                    && !matches!(repo, "" | "." | "..")
                    && owner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && repo
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            }) && url == format!("https://github.com/{id}")
        }
        _ => false,
    }
}
#[test]
fn fixed_sources_only() {
    assert!(original(
        "github-trending",
        "rust-lang/rust",
        "https://github.com/rust-lang/rust"
    ));
    assert!(!original("v2ex", "1", "https://localhost/t/1"));
    assert!(!original(
        "github-trending",
        "a/..",
        "https://github.com/a/.."
    ));
    assert!(original(
        "ithome",
        "123456",
        "https://www.ithome.com/0/123/456.htm"
    ));
    assert_eq!(
        source("v2ex").unwrap(),
        ("www.v2ex.com", "/api/topics/hot.json")
    );
    assert!(source("https://localhost/").is_err());
    assert_eq!(source("weibo").unwrap().0, "api.weibo.cn");
    assert_eq!(source("baidu").unwrap().0, "top.baidu.com");
    assert!(original(
        "baidu",
        "A & B",
        "https://www.baidu.com/s?wd=A+%26+B"
    ));
    assert!(original(
        "weibo",
        "热",
        "https://s.weibo.com/weibo?q=%E7%83%AD"
    ));
    assert!(!original(
        "weibo",
        "a",
        "https://s.weibo.com/weibo?q=a&url=x"
    ));
    assert!(!original(
        "baidu",
        "a",
        "https://www.baidu.com.evil.test/s?wd=a"
    ));
    assert_eq!(
        source("zhihu").unwrap(),
        ("api.zhihu.com", "/topstory/hot-list?limit=20")
    );
    assert_eq!(
        source("bilibili").unwrap(),
        (
            "api.bilibili.com",
            "/x/web-interface/ranking/v2?rid=0&type=all"
        )
    );
    assert!(original(
        "zhihu",
        "9007199254740993",
        "https://www.zhihu.com/question/9007199254740993"
    ));
    assert!(!original(
        "zhihu",
        "9007199254740993",
        "https://www.zhihu.com/question/9007199254740992"
    ));
    assert!(!original(
        "zhihu",
        "../",
        "https://www.zhihu.com/question/../"
    ));
    assert!(original(
        "bilibili",
        "BV1234567890",
        "https://www.bilibili.com/video/BV1234567890"
    ));
    assert!(!original(
        "bilibili",
        "BV1234567890",
        "https://www.bilibili.com.evil.test/video/BV1234567890"
    ));
    assert!(!original(
        "bilibili",
        "BV12345678/x",
        "https://www.bilibili.com/video/BV12345678/x"
    ));
    for key in ["zhihu", "bilibili"] {
        assert!(board_site(key).is_ok());
    }
    assert!(board_site("https://localhost/").is_err());
    assert!(source("github-trending/..").is_err());
}
