//! Offline opt-in Windows fixture. No product extension network or file API.
use super::{DesktopError, Installed, Registry, desktop};
use serde::{Deserialize, Serialize};
use std::{io, sync::Mutex};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl,
    webview::{NewWindowResponse, PermissionResponse, WebviewBuilder},
};

const LABEL: &str = "extension-native-proof";
const ID: &str = "fixtures.text";
const BYTES: &[u8] = include_bytes!("../../../extensions/native-proof/sample.adext");

#[derive(Default)]
struct Grant {
    digest: Option<String>,
    generation: u64,
    instance: Option<String>,
}
impl Grant {
    fn may_grant(&self, view_exists: bool) -> bool {
        // A failed/delayed close leaves an inert native object. It may never be
        // reauthorized by Grant, even though its label still exists.
        !view_exists || (self.instance.is_some() && self.digest.is_some())
    }
    fn may_reuse(&self, view_exists: bool) -> bool {
        view_exists && self.instance.is_some()
    }
    fn invalidate(&mut self, revoke: bool) -> Result<(), DesktopError> {
        self.instance = None;
        if revoke {
            self.digest = None;
        }
        self.generation = self.generation.checked_add(1).ok_or(DesktopError::Window)?;
        Ok(())
    }
}
pub(super) struct ProofRecord {
    digest: String,
    grant: Mutex<Grant>,
}
impl ProofRecord {
    pub(super) fn register(overlays: &[Installed]) -> io::Result<Self> {
        let p: serde_json::Value = serde_json::from_slice(BYTES)?;
        let m = &p["manifest"];
        if m["id"] != ID
            || m["apiVersion"] != "1.1"
            || m["permissions"].as_object().is_none_or(|s| !s.is_empty())
            || m["contributes"]["views"]["text"]["surface"] != "panel"
            || m["contributes"]["views"]["text"]["entry"] != "index.html"
            || m["main"] != "main.js"
            || p["files"]["main.js"].as_str().is_none()
            || p["files"]["index.html"].as_str().is_none()
            || overlays.iter().any(|e| e.package.manifest.id == ID)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "invalid or duplicate offline panel",
            ));
        }
        Ok(Self {
            digest: crate::resources::digest(BYTES),
            grant: Mutex::default(),
        })
    }
    fn accepts_instance(
        &self,
        id: &str,
        g: &Grant,
        digest: &str,
        generation: u64,
        instance: &str,
    ) -> bool {
        self.accepts(id, g, digest)
            && g.generation == generation
            && g.instance.as_deref() == Some(instance)
    }
    fn accepts(&self, id: &str, g: &Grant, digest: &str) -> bool {
        id == ID && self.digest == digest && g.digest.as_deref() == Some(digest)
    }
}
#[derive(Deserialize)]
pub(crate) enum FixtureAction {
    Grant,
    Revoke,
    Close,
    Open,
    Exists,
    ShowPopover,
    ClosePopover,
}
#[derive(Serialize)]
pub(crate) struct FixtureInfo {
    id: &'static str,
    digest: String,
}
fn root(app: &AppHandle, view: &Webview) -> Result<(), DesktopError> {
    if !desktop::isolated() || view.label() != "main" || app.state::<Registry>().1.is_none() {
        return Err(DesktopError::Unsupported);
    }
    Ok(())
}
#[tauri::command]
pub(crate) fn exn_fixture_manifest(
    app: AppHandle,
    webview: Webview,
) -> Result<FixtureInfo, DesktopError> {
    root(&app, &webview)?;
    let registry = app.state::<Registry>();
    let proof = registry.1.as_ref().ok_or(DesktopError::Unsupported)?;
    Ok(FixtureInfo {
        id: ID,
        digest: proof.digest.clone(),
    })
}
/// Acknowledges this compiled child wrapper, not an operation on user data.
/// The top-level value comes from the native initializer, never a URL or frame message.
#[tauri::command]
pub(crate) async fn exn_active_panel(
    app: AppHandle,
    webview: Webview,
    instance: String,
    generation: u64,
) -> Result<bool, DesktopError> {
    if !desktop::isolated() || webview.label() != LABEL {
        return Err(DesktopError::Unsupported);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let registry = app.state::<Registry>();
        let record = registry.1.as_ref().ok_or(DesktopError::Unsupported)?;
        let grant = record.grant.lock().map_err(|_| DesktopError::Busy)?;
        if record.accepts_instance(ID, &grant, &record.digest, generation, &instance) {
            Ok(true)
        } else {
            Err(DesktopError::Unsupported)
        }
    })
    .await
    .map_err(|_| DesktopError::Window)?
}
/// No arguments, no application data, no side effects.
#[tauri::command]
pub(crate) fn exn_offline_canary() -> &'static str {
    "exn-constant"
}
#[tauri::command]
pub(crate) async fn exn_fixture(
    app: AppHandle,
    webview: Webview,
    action: FixtureAction,
) -> Result<bool, DesktopError> {
    root(&app, &webview)?;
    tauri::async_runtime::spawn_blocking(move || run(&app, action))
        .await
        .map_err(|_| DesktopError::Window)?
}
fn run(app: &AppHandle, action: FixtureAction) -> Result<bool, DesktopError> {
    let registry = app.state::<Registry>();
    let r = registry.1.as_ref().ok_or(DesktopError::Unsupported)?;
    let mut g = r.grant.lock().map_err(|_| DesktopError::Busy)?;
    let current = app.get_webview(LABEL);
    match action {
        FixtureAction::Grant => {
            if !g.may_grant(current.is_some()) {
                return Err(DesktopError::Busy);
            }
            g.digest = Some(r.digest.clone());
            Ok(true)
        }
        FixtureAction::ShowPopover => {
            desktop::proof_popover(app)?;
            Ok(true)
        }
        FixtureAction::ClosePopover => {
            if let Some(w) = app.get_webview_window("popover") {
                w.destroy()?
            }
            Ok(false)
        }
        FixtureAction::Exists => Ok(current.is_some()),
        FixtureAction::Close | FixtureAction::Revoke => {
            g.invalidate(matches!(action, FixtureAction::Revoke))?;
            if let Some(v) = current {
                v.close()?
            }
            Ok(false)
        }
        FixtureAction::Open => {
            if !r.accepts(ID, &g, &r.digest) {
                return Err(DesktopError::Unsupported);
            }
            if current.is_some() {
                return if g.may_reuse(true) {
                    Ok(true)
                } else {
                    Err(DesktopError::Busy)
                };
            }
            // A native window may also be destroyed independently of its registry.
            // Never reuse its last instance when creating the replacement.
            if g.instance.is_some() {
                g.invalidate(false)?;
            }
            let parent = app.get_window("main").ok_or(DesktopError::Window)?;
            // Only an explicitly interactive, isolated test run gets a painted,
            // focused native parent. Never change ordinary debug/release behavior.
            let interactive = std::env::var_os("AGENTDECK_EXN_VISIBLE").as_deref()
                == Some(std::ffi::OsStr::new("1"));
            if interactive {
                parent.show()?;
                parent.set_focus()?;
            }
            let mut target = app
                .config()
                .build
                .dev_url
                .as_ref()
                .ok_or(DesktopError::Window)?
                .join("exn-proof.html")
                .map_err(|_| DesktopError::Window)?;
            if target.scheme() != "http" || target.host_str() != Some("localhost") {
                return Err(DesktopError::Unsupported);
            }
            target.set_fragment(Some(&format!("{}.{}", r.digest, g.generation)));
            use ring::rand::{SecureRandom, SystemRandom};
            let mut bytes = [0u8; 32];
            SystemRandom::new()
                .fill(&mut bytes)
                .map_err(|_| DesktopError::Window)?;
            let instance = crate::resources::digest(&bytes);
            let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(target.clone()))
                .initialization_script(format!(
                    "if (self === top) Object.defineProperty(window, 'exnInstance', {{value:'{instance}'}})"
                ))
                .disable_drag_drop_handler()
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_permission_request(|_, _| PermissionResponse::Deny)
                .on_download(|_, _| false)
                .on_navigation(move |u| navigation_allowed(&target, u));
            let child = parent.add_child(
                builder,
                LogicalPosition::new(200., 60.),
                LogicalSize::new(640., 360.),
            )?;
            g.instance = Some(instance);
            if interactive {
                if let Err(error) = child.set_focus() {
                    g.invalidate(false)?;
                    child.close()?;
                    return Err(error.into());
                }
            }
            Ok(true)
        }
    }
}
fn navigation_allowed(expected: &tauri::Url, actual: &tauri::Url) -> bool {
    actual == expected || actual.as_str() == "about:srcdoc"
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grant_is_specific_to_registered_identity_and_exact_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let duplicate = super::super::BUILTIN.replace("agentdeck.chestnut", ID);
        let overlay = Installed::load(tmp.path(), duplicate.as_bytes()).unwrap();
        assert!(ProofRecord::register(&[overlay]).is_err());
        let r = ProofRecord::register(&[]).unwrap();
        let g = Grant {
            digest: Some(r.digest.clone()),
            generation: 1,
            instance: None,
        };
        assert!(r.accepts(ID, &g, &r.digest));
        assert!(!r.accepts("agentdeck.chestnut", &g, &r.digest));
        assert!(!r.accepts(ID, &g, &crate::resources::digest(b"changed fixture")));
        assert!(!r.accepts(ID, &Grant::default(), &r.digest));
        let previous = Grant {
            digest: Some(r.digest.clone()),
            instance: Some("old-tag".into()),
            generation: 1,
        };
        let current = Grant {
            digest: Some(r.digest.clone()),
            instance: Some("new-tag".into()),
            generation: 2,
        };
        assert!(r.accepts_instance(ID, &current, &r.digest, 2, "new-tag"));
        assert!(!r.accepts_instance(ID, &current, &r.digest, 1, "old-tag"));
        assert!(!r.accepts_instance(ID, &previous, &r.digest, 2, "new-tag"));
        assert!(!r.accepts_instance(ID, &Grant::default(), &r.digest, 1, "old-tag"));
        assert!(!r.accepts_instance(ID, &current, &r.digest, 1, "new-tag"));
        assert!(!r.accepts_instance(ID, &current, &r.digest, 2, "old-tag"));
        // Simulate a native close returning an error or deferring destruction.
        let mut stale = Grant {
            digest: Some(r.digest.clone()),
            instance: Some("old-tag".into()),
            generation: 1,
        };
        assert!(stale.may_reuse(true) && stale.may_grant(true));
        stale.invalidate(false).unwrap();
        assert!(!stale.may_reuse(true) && !stale.may_grant(true));
        assert!(stale.may_grant(false));
        assert!(!r.accepts_instance(ID, &stale, &r.digest, 1, "old-tag"));
        stale.invalidate(true).unwrap();
        assert!(stale.digest.is_none() && stale.instance.is_none());
        assert!(!stale.may_grant(true));
        // Static policy only: no file access, network request or real profile.
        let target = tauri::Url::parse("http://localhost:1420/exn-proof.html#example").unwrap();
        assert!(navigation_allowed(&target, &target));
        assert!(navigation_allowed(
            &target,
            &tauri::Url::parse("about:srcdoc").unwrap()
        ));
        for other in [
            "file:///synthetic/nonexistent",
            "https://example.invalid/fixture",
            "http://localhost:1420/other",
        ] {
            assert!(!navigation_allowed(
                &target,
                &tauri::Url::parse(other).unwrap()
            ));
        }
    }
}
