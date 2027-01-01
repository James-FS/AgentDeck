//! Local overlay packages. Only the shipped package and explicit development
//! packages in an isolated debug profile participate. No install scripts.
mod overlay;
pub(crate) mod news;
#[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
pub(crate) mod panel_fixture;

use crate::desktop::{self, DesktopError, extension_activity};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};
use tauri::{AppHandle, Manager, WebviewWindow};

pub(crate) use overlay::{OverlayPointer, Placement, PlacementRequest, configure, pointer};
const BUILTIN: &str = include_str!("builtin.adext");
const PREFIX: &str = "extension-";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Package {
    manifest: Manifest,
    icon: Option<String>,
    files: BTreeMap<String, String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    id: String,
    name: String,
    name_en: String,
    description: String,
    description_en: String,
    version: String,
    api_version: String,
    main: String,
    contributes: Contributions,
    permissions: Permissions,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contributions {
    commands: BTreeMap<String, Command>,
    views: BTreeMap<String, View>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Command {
    title: String,
    title_en: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Permissions {
    #[serde(rename = "activity.summary", default)]
    activity: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct View {
    surface: String,
    entry: String,
    width: u32,
    height: u32,
    hit: Hit,
}
#[derive(Clone, Copy, Deserialize, Serialize, Type)]
#[serde(deny_unknown_fields)]
pub(crate) struct Hit {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

#[derive(Serialize, Type, Clone)]
pub(crate) struct ExtensionInfo {
    pub id: String,
    name: String,
    name_en: String,
    description: String,
    description_en: String,
    icon: Option<String>,
    version: String,
    title: String,
    title_en: String,
    activity: bool,
    enabled: bool,
    visible: bool,
    failed: bool,
}

#[derive(Serialize, Type)]
pub(crate) struct OverlaySource {
    main: String,
    page: String,
    view: String,
    command: String,
    hit: Hit,
    activity: bool,
}

struct Installed {
    package: Package,
    bridge: String,
    marker: PathBuf,
    label: String,
    enabled: AtomicBool,
    visible: AtomicBool,
    failed: AtomicBool,
    changing: AtomicBool,
}

pub(crate) struct Registry(
    Vec<Installed>,
    #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
    Option<panel_fixture::ProofRecord>,
);

fn valid_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 60
        && value
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

impl Installed {
    fn load(root: &Path, bytes: &[u8]) -> io::Result<Self> {
        let package: Package = serde_json::from_slice(bytes)?;
        let m = &package.manifest;
        let unsupported =
            || io::Error::new(io::ErrorKind::InvalidData, "Invalid local overlay package");
        let (publisher, name) = m.id.split_once('.').ok_or_else(unsupported)?;
        // v1 activates a single command and one overlay. The files are immutable
        // strings in the package, never paths to be resolved on the user's disk.
        if !valid_name(publisher)
            || !valid_name(name)
            || m.api_version != "1.0"
            || semver::Version::parse(&m.version).is_err()
            || m.contributes.views.len() != 1
            || m.contributes.commands.len() != 1
            || !package.files.contains_key(&m.main)
        {
            return Err(unsupported());
        }
        let (id, v) = m.contributes.views.first_key_value().unwrap();
        let (command, c) = m.contributes.commands.first_key_value().unwrap();
        let h = v.hit;
        if v.surface != "overlay"
            || !valid_name(id)
            || !valid_name(command)
            || [
                &m.name,
                &m.name_en,
                &c.title,
                &c.title_en,
                &m.description,
                &m.description_en,
            ]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 180)
            || !package.files.contains_key(&v.entry)
            || !(1..=640).contains(&v.width)
            || !(1..=640).contains(&v.height)
            || h.width == 0
            || h.height == 0
            || h.x.saturating_add(h.width) > v.width
            || h.y.saturating_add(h.height) > v.height
        {
            return Err(unsupported());
        }
        // Consent belongs to these exact bytes, not to a mutable package name.
        let marker = root.join(format!(
            "extension-{}.enabled",
            crate::resources::digest(bytes)
        ));
        let enabled = marker.try_exists()?;
        if enabled {
            crate::backup::check(&marker)?;
        }
        let label = format!("{PREFIX}{publisher}_{name}_{id}");
        use ring::rand::{SecureRandom, SystemRandom};
        let mut token = [0u8; 32];
        SystemRandom::new()
            .fill(&mut token)
            .map_err(|_| io::Error::other("Overlay initialization"))?;
        Ok(Self {
            package,
            bridge: crate::resources::digest(&token),
            marker,
            label,
            enabled: AtomicBool::new(enabled),
            visible: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            changing: AtomicBool::new(false),
        })
    }
    fn view(&self) -> &View {
        self.package
            .manifest
            .contributes
            .views
            .first_key_value()
            .unwrap()
            .1
    }
    fn set_enabled(&self, enabled: bool) -> io::Result<()> {
        if enabled {
            fs::File::create_new(&self.marker)?;
        } else {
            fs::remove_file(&self.marker)?;
        }
        self.enabled.store(enabled, Ordering::Release);
        Ok(())
    }
    fn info(&self) -> ExtensionInfo {
        let m = &self.package.manifest;
        let c = m.contributes.commands.first_key_value().unwrap().1;
        ExtensionInfo {
            id: m.id.clone(),
            name: m.name.clone(),
            name_en: m.name_en.clone(),
            description: m.description.clone(),
            description_en: m.description_en.clone(),
            icon: self.package.icon.clone(),
            version: m.version.clone(),
            title: c.title.clone(),
            title_en: c.title_en.clone(),
            activity: m.permissions.activity,
            enabled: self.enabled.load(Ordering::Acquire),
            visible: self.visible.load(Ordering::Acquire),
            failed: self.failed.load(Ordering::Acquire),
        }
    }
}

impl Registry {
    pub(crate) fn load(root: &Path) -> io::Result<Self> {
        let entries = vec![Installed::load(root, BUILTIN.as_bytes())?];
        #[cfg(debug_assertions)]
        let entries = {
            let mut entries = entries;
            let folder = root.join("extensions");
            if desktop::isolated() && folder.try_exists()? {
                crate::backup::check(&folder)?;
                for file in fs::read_dir(folder)? {
                    let path = file?.path();
                    if path.extension().is_some_and(|v| v == "adext") {
                        crate::backup::check(&path)?;
                        if path.metadata()?.len() > 4 * 1024 * 1024 {
                            return Err(io::ErrorKind::FileTooLarge.into());
                        }
                        let ext = Installed::load(root, &fs::read(&path)?)?;
                        if entries
                            .iter()
                            .any(|p| p.package.manifest.id == ext.package.manifest.id)
                        {
                            return Err(io::ErrorKind::AlreadyExists.into());
                        }
                        entries.push(ext);
                    }
                }
            }
            entries
        };
        Self::from_entries(entries)
    }
    fn from_entries(entries: Vec<Installed>) -> io::Result<Self> {
        #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
        let proof = if desktop::isolated() {
            Some(panel_fixture::ProofRecord::register(&entries)?)
        } else {
            None
        };
        Ok(Self(
            entries,
            #[cfg(all(windows, debug_assertions, feature = "exn-native-proof"))]
            proof,
        ))
    }
    pub(crate) fn list(&self) -> Vec<ExtensionInfo> {
        self.0.iter().map(Installed::info).collect()
    }
    fn owner(&self, label: &str) -> Result<&Installed, DesktopError> {
        self.0
            .iter()
            .find(|e| e.label == label && e.enabled.load(Ordering::Acquire))
            .ok_or(DesktopError::Unsupported)
    }
}

#[derive(Deserialize, Type, Clone, Copy)]
pub(crate) enum ExtensionAction {
    Enable,
    Disable,
    Show,
    Hide,
}

pub(crate) fn manage(
    app: &AppHandle,
    id: &str,
    action: ExtensionAction,
) -> Result<(), DesktopError> {
    let registry = app.state::<Registry>();
    let entry = registry
        .0
        .iter()
        .find(|p| p.package.manifest.id == id)
        .ok_or(DesktopError::InvalidQuery)?;
    if entry.changing.swap(true, Ordering::AcqRel) {
        return Err(DesktopError::Busy);
    }
    let result = apply(app, entry, action);
    entry.changing.store(false, Ordering::Release);
    desktop::changed(app);
    result
}

fn apply(app: &AppHandle, entry: &Installed, action: ExtensionAction) -> Result<(), DesktopError> {
    let current = app.get_webview_window(&entry.label);
    match action {
        ExtensionAction::Enable => entry.set_enabled(true).map_err(|_| DesktopError::Settings),
        ExtensionAction::Disable => {
            if let Some(w) = current {
                w.destroy()?;
            }
            entry.set_enabled(false).map_err(|_| DesktopError::Settings)
        }
        ExtensionAction::Hide => current
            .ok_or(DesktopError::Window)?
            .destroy()
            .map_err(Into::into),
        ExtensionAction::Show => {
            if !entry.enabled.load(Ordering::Acquire) {
                return Err(DesktopError::Unsupported);
            }
            if current.is_some() {
                return Ok(());
            }
            entry.failed.store(false, Ordering::Release);
            overlay::open(app, entry)
        }
    }
}

pub(crate) fn source(window: &WebviewWindow) -> Result<OverlaySource, DesktopError> {
    let registry = window.state::<Registry>();
    let entry = registry.owner(window.label())?;
    let m = &entry.package.manifest;
    let (id, v) = m.contributes.views.first_key_value().unwrap();
    Ok(OverlaySource {
        main: entry.package.files[&m.main].clone(),
        page: entry.package.files[&v.entry].clone(),
        view: id.clone(),
        command: m.contributes.commands.first_key_value().unwrap().0.clone(),
        hit: v.hit,
        activity: m.permissions.activity,
    })
}

pub(crate) fn summary(
    window: &WebviewWindow,
) -> Result<extension_activity::ActivitySummary, DesktopError> {
    let registry = window.state::<Registry>();
    if !registry
        .owner(window.label())?
        .package
        .manifest
        .permissions
        .activity
    {
        return Err(DesktopError::Unsupported);
    }
    extension_activity::summary(window.app_handle())
}

pub(crate) fn listen(app: &AppHandle) {
    use tauri::Listener;
    for event in ["desktop-state-changed", "usage-updated"] {
        let handle = app.clone();
        app.listen(event, move |_| {
            for entry in &handle.state::<Registry>().0 {
                if entry.visible.load(Ordering::Acquire)
                    && entry.package.manifest.permissions.activity
                    && let Some(window) = handle.get_webview_window(&entry.label)
                    && let Err(error) =
                        window.eval("window.dispatchEvent(new Event('activity-changed'))")
                {
                    eprintln!("extension activity: {error}")
                }
            }
        });
    }
}

// No general application commands from extension windows, even if a page
// managed to access the top-level bridge. Tauri core permissions remain empty.
pub(crate) fn authorized(message: &tauri::ipc::InvokeMessage<tauri::Wry>) -> bool {
    let webview = message.webview_ref();
    let label = webview.label();
    if !allowed(label, message.command()) {
        return false;
    }
    if !label.starts_with(PREFIX) {
        return true;
    }
    // WebView2 injects its internal objects even in subframes. Only the top
    // document receives this per-instance proof, never sent to the iframe.
    let registry = webview.state::<Registry>();
    registry.owner(label).is_ok_and(|owner| {
        message
            .headers()
            .get("x-overlay-bridge")
            .is_some_and(|value| value.as_bytes() == owner.bridge.as_bytes())
    })
}

fn allowed(label: &str, command: &str) -> bool {
    if command == "news_request" || label == "news-panel" {
        return command == "news_request" && label == "news-panel";
    }
    if command == "news_panel" {
        return label == "main";
    }
    // An embedded child never inherits the main document's application commands.
    if label == "extension-native-proof"
        || (!matches!(label, "main" | "popover") && !label.starts_with(PREFIX))
    {
        return false;
    }
    if command == "manage_extension" {
        return label == "main";
    }
    let overlay = matches!(
        command,
        "overlay_source" | "overlay_summary" | "configure_overlay" | "overlay_pointer"
    );
    label.starts_with(PREFIX) == overlay
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn child_view_does_not_inherit_main_or_overlay_grants() {
        assert!(allowed("main", "news_panel"));
        assert!(!allowed("main", "news_request"));
        assert!(!allowed("news-panel", "news_panel"));
        assert!(!allowed("news-panel", "probe"));
        assert!(allowed("news-panel", "news_request"));
        assert!(!allowed("popover", "news_panel"));
        for command in [
            "probe",
            "manage_extension",
            "overlay_source",
            "overlay_summary",
        ] {
            assert!(!allowed("extension-native-proof", command));
        }
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let grants = config["app"]["security"]["capabilities"]
            .as_array()
            .unwrap();
        for grant in grants {
            assert!(grant.get("windows").is_none());
            let views = grant["webviews"].as_array().unwrap();
            assert!(
                views
                    .iter()
                    .all(|v| matches!(v.as_str(), Some("main" | "popover")))
            );
        }
    }

    #[test]
    fn bundled_overlay_is_disabled_until_granted_and_bound_to_its_package() {
        let root = tempfile::tempdir().unwrap();
        let load = || Installed::load(root.path(), BUILTIN.as_bytes()).unwrap();
        let pkg = load();
        let id = pkg.label.clone();
        assert!(!pkg.enabled.load(Ordering::Acquire));
        assert!(!allowed(&id, "get_live_monitor"));
        assert!(!allowed(&id, "manage_extension"));
        assert!(!allowed(&id, "request_exit"));
        assert!(allowed(&id, "overlay_summary"));
        assert!(!allowed("main", "overlay_source"));
        assert!(allowed("main", "manage_extension"));
        assert!(!allowed("popover", "manage_extension"));
        pkg.set_enabled(true).unwrap();
        let registry = Registry::from_entries(vec![load()]).unwrap();
        assert!(registry.owner(&id).is_ok());
        assert!(registry.owner("main").is_err());
        let other = Installed::load(root.path(), format!("{BUILTIN} ").as_bytes()).unwrap();
        assert!(!other.enabled.load(Ordering::Acquire));
        pkg.set_enabled(false).unwrap();
        assert!(
            Registry::from_entries(vec![load()])
                .unwrap()
                .owner(&id)
                .is_err()
        );
    }
    #[test]
    fn invalid_extensions_cannot_register_unknown_powers_or_out_of_bounds_surfaces() {
        let temp = tempfile::tempdir().unwrap();
        let invalid = |update: fn(&mut serde_json::Value)| {
            let mut value = serde_json::from_str(BUILTIN).unwrap();
            update(&mut value);
            assert!(Installed::load(temp.path(), &serde_json::to_vec(&value).unwrap()).is_err());
        };
        invalid(|v| v["manifest"]["permissions"]["shell"] = true.into());
        invalid(|v| v["manifest"]["apiVersion"] = "2.0".into());
        invalid(|v| v["manifest"]["id"] = "../other".into());
        invalid(|v| v["manifest"]["contributes"]["views"]["buddy"]["hit"]["width"] = 500.into());
        invalid(|v| v["manifest"]["main"] = "missing.js".into());
    }
}
