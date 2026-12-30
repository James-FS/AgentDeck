use super::{DesktopError, Hit, Installed, Registry, desktop};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::atomic::Ordering;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
    webview::{NewWindowResponse, PermissionResponse},
};

#[derive(Deserialize, Type)]
pub(crate) enum PlacementRequest {
    Default,
    Restore { x: i32, y: i32 },
    Moved,
}
#[derive(Serialize, Type)]
pub(crate) struct Placement {
    x: i32,
    y: i32,
    below: bool,
}
#[derive(Deserialize, Type)]
pub(crate) enum OverlayPointer {
    Enter,
    Leave,
    Drag,
    Hide,
    Failed,
}

pub(super) fn open(app: &AppHandle, entry: &Installed) -> Result<(), DesktopError> {
    let v = entry.view();
    let expected = if cfg!(feature = "custom-protocol") {
        "http://tauri.localhost/overlay.html".to_string()
    } else {
        app.config()
            .build
            .dev_url
            .as_ref()
            .ok_or(DesktopError::Window)?
            .join("overlay.html")
            .map_err(|_| DesktopError::Window)?
            .to_string()
    };
    let mut builder =
        WebviewWindowBuilder::new(app, &entry.label, WebviewUrl::App("overlay.html".into()))
            .title(format!("AgentDeck · {}", entry.package.manifest.name))
            .visible(false)
            .focused(false)
            .focusable(false)
            .transparent(true)
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .maximizable(false)
            .inner_size(v.width.into(), v.height.into())
            .disable_drag_drop_handler()
            .on_new_window(|_, _| NewWindowResponse::Deny)
            .on_permission_request(|_, _| PermissionResponse::Deny)
            .on_download(|_, _| false)
            .initialization_script(format!(
                "if (self === top) Object.defineProperty(window, 'overlayProof', {{value:'{}'}})",
                entry.bridge
            ))
            .on_navigation(move |url| url.as_str() == expected || url.as_str() == "about:srcdoc");
    if let Some(dir) = std::env::var_os("AGENTDECK_P0_WEBVIEW") {
        builder = builder.data_directory(dir.into())
    }
    let w = builder.build().map_err(|_| DesktopError::Window)?;
    let handle = app.clone();
    let label = entry.label.clone();
    w.on_window_event(move |event| match event {
        WindowEvent::Destroyed => {
            if let Some(entry) = handle
                .state::<Registry>()
                .0
                .iter()
                .find(|e| e.label == label)
            {
                entry.visible.store(false, Ordering::Release);
            }
            desktop::changed(&handle)
        }
        WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. } => {
            if let Some(window) = handle.get_webview_window(&label)
                && let Err(e) = window.eval("window.dispatchEvent(new Event('overlay-moved'))")
            {
                eprintln!("overlay position: {e}")
            }
        }
        _ => {}
    });
    Ok(())
}

fn scale_px(n: u32, scale: f64) -> i32 {
    (f64::from(n) * scale).round() as i32
}
fn constrain(point: i32, origin: i32, extent: u32, size: i32) -> i32 {
    point.clamp(origin, origin.saturating_add((extent as i32 - size).max(0)))
}

pub(crate) fn configure(
    w: &WebviewWindow,
    request: PlacementRequest,
    scale: f64,
) -> Result<Placement, DesktopError> {
    if !scale.is_finite() || !(0.25..=10.).contains(&scale) {
        return Err(DesktopError::InvalidQuery);
    }
    let catalog = w.state::<Registry>();
    let entry = catalog.owner(w.label())?;
    let v = entry.view();
    let px = |n| scale_px(n, scale);
    let (width, height) = (px(v.width), px(v.height));
    let hit = v.hit;
    let point = match request {
        PlacementRequest::Default => None,
        PlacementRequest::Restore { x, y } => Some(PhysicalPosition::new(x, y)),
        PlacementRequest::Moved => Some(w.outer_position()?),
    };
    let target = if let Some(p) = point {
        w.monitor_from_point(
            f64::from(p.x) + f64::from(width) / 2.,
            f64::from(p.y) + f64::from(height) / 2.,
        )?
    } else {
        let p = w.cursor_position()?;
        w.monitor_from_point(p.x, p.y)?
    };
    let screen = match target {
        Some(s) => s,
        None => w.primary_monitor()?.ok_or(DesktopError::Window)?,
    };
    let area = screen.work_area();
    let pos = point.unwrap_or_else(|| {
        PhysicalPosition::new(
            area.position.x + area.size.width as i32 - width - px(12),
            area.position.y + area.size.height as i32 - px(hit.y + hit.height + 18),
        )
    });
    let x = constrain(pos.x, area.position.x, area.size.width, width);
    // Only the interactive part needs to fit vertically. The non-interactive
    // content can flip below it near the top of a monitor.
    let y = constrain(
        pos.y.saturating_add(px(hit.y)),
        area.position.y,
        area.size.height,
        px(hit.height),
    ) - px(hit.y);
    let size = PhysicalSize::new(width as u32, height as u32);
    let desired = PhysicalPosition::new(x, y);
    let resized = w.outer_size()? != size;
    if resized {
        w.set_size(size)?;
    }
    if w.outer_position()? != desired {
        w.set_position(desired)?;
    }
    if resized
        || !matches!(request, PlacementRequest::Moved)
        || !entry.visible.load(Ordering::Acquire)
    {
        clip(w, Some(hit), scale)?;
    }
    if !entry.visible.load(Ordering::Acquire) {
        if !desktop::isolated() {
            w.show()?;
        }
        entry.visible.store(true, Ordering::Release);
        desktop::changed(w.app_handle())
    }
    Ok(Placement {
        x,
        y,
        below: y < area.position.y,
    })
}

// Windows hit-tests even fully transparent WebView2 pixels. Limit the native
// window region to the declared interaction rectangle when outside it. While
// hovering, expose the tooltip band; leaving the target clips it immediately.
#[cfg(windows)]
fn clip(w: &WebviewWindow, rect: Option<Hit>, scale: f64) -> Result<(), DesktopError> {
    use windows_sys::Win32::Graphics::Gdi::{CreateRectRgn, DeleteObject, SetWindowRgn};
    let hwnd = w.hwnd()?.0;
    let region = match rect {
        None => std::ptr::null_mut(),
        Some(r) => {
            let px = |n| scale_px(n, scale);
            // SAFETY: integer window-local coordinates, no borrowed resources.
            let region =
                unsafe { CreateRectRgn(px(r.x), px(r.y), px(r.x + r.width), px(r.y + r.height)) };
            if region.is_null() {
                return Err(DesktopError::Window);
            }
            region
        }
    };
    // SAFETY: the WebviewWindow owns hwnd. On success Windows owns the region.
    if unsafe { SetWindowRgn(hwnd, region, 1) } == 0 {
        if !region.is_null() {
            unsafe { DeleteObject(region) };
        }
        return Err(DesktopError::Window);
    }
    Ok(())
}
#[cfg(not(windows))]
fn clip(_: &WebviewWindow, _: Option<Hit>, _: f64) -> Result<(), DesktopError> {
    Err(DesktopError::Unsupported)
}

pub(crate) fn pointer(
    w: &WebviewWindow,
    action: OverlayPointer,
    scale: f64,
) -> Result<(), DesktopError> {
    let catalog = w.state::<Registry>();
    let entry = catalog.owner(w.label())?;
    if !scale.is_finite() || !(0.25..=10.).contains(&scale) {
        return Err(DesktopError::InvalidQuery);
    }
    match action {
        OverlayPointer::Enter => clip(w, None, scale),
        OverlayPointer::Leave => clip(w, Some(entry.view().hit), scale),
        OverlayPointer::Drag => w.start_dragging().map_err(Into::into),
        OverlayPointer::Hide => w.destroy().map_err(Into::into),
        OverlayPointer::Failed => {
            entry.failed.store(true, Ordering::Release);
            w.destroy().map_err(Into::into)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_interaction_inside_secondary_work_area() {
        assert_eq!(constrain(-120, -1920, 1920, 224), -224);
        assert_eq!(constrain(2800, -1920, 1920, 224), -224);
        assert_eq!(constrain(-700, 0, 1200, 96), 0);
        assert_eq!(constrain(100, 24, 72, 96), 24);
        assert_eq!(scale_px(88, 1.25), 110);
    }
}
