//! Offline staging harness for the native multi-WebView decision, not a product
//! service. Built only for Windows Debug with the exn-native-proof feature.
use super::{DesktopError, desktop};
use serde::Deserialize;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl,
    webview::{NewWindowResponse, PermissionResponse, WebviewBuilder},
};

const LABEL: &str = "extension-native-proof";

#[derive(Deserialize)]
pub(crate) enum FixtureAction {
    Open,
    Close,
    Exists,
}

#[tauri::command]
pub(crate) async fn exn_fixture(
    app: AppHandle,
    webview: Webview,
    action: FixtureAction,
) -> Result<bool, DesktopError> {
    if !desktop::isolated() || webview.label() != "main" {
        return Err(DesktopError::Unsupported);
    }
    tauri::async_runtime::spawn_blocking(move || run(&app, action))
        .await
        .map_err(|_| DesktopError::Window)?
}

fn run(app: &AppHandle, action: FixtureAction) -> Result<bool, DesktopError> {
    let current = app.get_webview(LABEL);
    match action {
        FixtureAction::Exists => Ok(current.is_some()),
        FixtureAction::Close => {
            if let Some(view) = current {
                view.close()?;
            }
            Ok(false)
        }
        FixtureAction::Open => {
            if current.is_some() {
                return Ok(true);
            }
            let parent = app.get_window("main").ok_or(DesktopError::Window)?;
            let expected = app
                .config()
                .build
                .dev_url
                .as_ref()
                .ok_or(DesktopError::Window)?
                .join("exn-proof.html")
                .map_err(|_| DesktopError::Window)?;
            let builder = WebviewBuilder::new(LABEL, WebviewUrl::App("exn-proof.html".into()))
                .disable_drag_drop_handler()
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_permission_request(|_, _| PermissionResponse::Deny)
                .on_download(|_, _| false)
                .on_navigation(move |url| url == &expected || url.as_str() == "about:srcdoc");
            parent.add_child(
                builder,
                LogicalPosition::new(200., 60.),
                LogicalSize::new(640., 360.),
            )?;
            Ok(true)
        }
    }
}
