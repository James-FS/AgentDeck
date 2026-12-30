use crate::desktop::{DesktopError, extension_activity::ActivitySummary};
use crate::extensions::{
    self, ExtensionAction, OverlayPointer, OverlaySource, Placement, PlacementRequest,
};

#[tauri::command]
pub(super) async fn manage_extension(
    app: tauri::AppHandle,
    id: String,
    action: ExtensionAction,
) -> Result<(), DesktopError> {
    tauri::async_runtime::spawn_blocking(move || extensions::manage(&app, &id, action))
        .await
        .map_err(|_| DesktopError::Window)?
}
#[tauri::command]
pub(super) fn overlay_source(window: tauri::WebviewWindow) -> Result<OverlaySource, DesktopError> {
    extensions::source(&window)
}
#[tauri::command]
pub(super) async fn overlay_summary(
    window: tauri::WebviewWindow,
) -> Result<ActivitySummary, DesktopError> {
    tauri::async_runtime::spawn_blocking(move || extensions::summary(&window))
        .await
        .map_err(|_| DesktopError::Usage)?
}
#[tauri::command]
pub(super) fn configure_overlay(
    window: tauri::WebviewWindow,
    request: PlacementRequest,
    scale: f64,
) -> Result<Placement, DesktopError> {
    extensions::configure(&window, request, scale)
}
#[tauri::command]
pub(super) fn overlay_pointer(
    window: tauri::WebviewWindow,
    action: OverlayPointer,
    scale: f64,
) -> Result<(), DesktopError> {
    extensions::pointer(&window, action, scale)
}
