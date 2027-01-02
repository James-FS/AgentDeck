pub(crate) mod antigravity;
pub(crate) mod claude;
pub mod codex;
mod components;
pub(crate) mod harness;
mod plugin_settings;
pub(crate) mod workbuddy;
pub(crate) mod zcode;

use crate::resources::{
    Agent, Binding, Client, Discovery, Failure, IndexError, SkillCache, Summary, digest, path_text,
};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};

pub fn discover(
    client: Client,
    root: PathBuf,
    method: Discovery,
) -> Result<Option<Agent>, IndexError> {
    match client {
        Client::Codex => codex::discover(root, method),
        Client::ClaudeCode => claude::discover(root, method),
        Client::DeepSeekHarness => harness::discover(root, method),
    }
}

// Only default client roots establish the location of the user's shared home.
// A manually selected directory must not cause its siblings to be scanned.
pub(crate) fn shared_skills(agent: &Agent) -> Result<Option<PathBuf>, IndexError> {
    if agent.discovery != Discovery::DefaultHome {
        return Ok(None);
    }
    let root = Path::new(&agent.root);
    match agent.client {
        Client::Codex if root.ends_with(".codex") => {}
        Client::DeepSeekHarness if root.file_name() == Some(std::ffi::OsStr::new(".dsh")) => {
            if !cfg!(test)
                && !(cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some())
                && std::env::var_os("DSH_AGENTS_HOME").is_some()
            {
                return Ok(None);
            }
        }
        _ => return Ok(None),
    }
    let skills = root.with_file_name(".agents").join("skills");
    if !skills.try_exists()? {
        return Ok(None);
    }
    if skills.canonicalize()? != skills {
        return Err(IndexError::InvalidRoot);
    }
    Ok(Some(skills))
}

pub struct SkillScan {
    pub controls: Option<codex::Controls>,
    pub entries: Vec<(Summary, Binding)>,
}

pub fn scan(
    db: &rusqlite::Connection,
    agent: &Agent,
    cached: Option<codex::Controls>,
    cache: &crate::resources::CodexCache,
) -> Result<SkillScan, Failure> {
    match agent.client {
        Client::Codex => {
            let controls = codex::controls(db, agent, cached)?;
            let entries = codex::scan(agent, controls.as_ref(), cache)?;
            Ok(SkillScan { controls, entries })
        }
        Client::ClaudeCode => Ok(SkillScan {
            controls: None,
            entries: claude::scan(agent, &SkillCache::new())?,
        }),
        Client::DeepSeekHarness => Ok(SkillScan {
            controls: None,
            entries: harness::scan(agent, &SkillCache::new())?,
        }),
    }
}

/// Physical identity and digest come from the same open file. Keep the
/// original entry path for the binding, even when this path is shared.
pub(super) struct SkillFile {
    pub id: String,
    pub path: String,
    pub version: String,
    pub bytes: Vec<u8>,
}

impl SkillFile {
    pub fn cached<'a>(&self, cache: &'a crate::resources::CodexCache) -> Option<&'a Summary> {
        cache
            .get(&self.id)
            .filter(|s| s.version.as_deref() == Some(self.version.as_str()))
    }
}

pub(super) fn read_skill_file(file: &Path) -> Result<SkillFile, IndexError> {
    read_skill_file_bounded(file, u64::MAX)
}

pub(super) fn read_skill_file_bounded(
    file: &Path,
    max_bytes: u64,
) -> Result<SkillFile, IndexError> {
    let physical = file.canonicalize()?;
    if !physical.metadata()?.is_file() {
        return Err(IndexError::InvalidConfig);
    }
    let handle = fs::File::open(&physical)?;
    let id = file_id(&handle)?;
    let mut bytes = Vec::new();
    handle
        .take(max_bytes.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max_bytes {
        return Err(IndexError::RestrictedPreview);
    }
    Ok(SkillFile {
        id,
        path: path_text(&physical)?,
        version: digest(&bytes),
        bytes,
    })
}
#[cfg(windows)]
pub(crate) fn file_id(file: &fs::File) -> std::io::Result<String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ID_INFO, FileIdInfo, GetFileInformationByHandleEx,
    };
    let mut info = FILE_ID_INFO::default();
    // SAFETY: the borrowed file remains open and the output buffer matches FileIdInfo.
    let ok = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FileIdInfo,
            (&raw mut info).cast(),
            size_of::<FILE_ID_INFO>() as u32,
        )
    };
    if ok == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(format!(
        "skill:{:016x}:{:032x}",
        info.VolumeSerialNumber,
        u128::from_le_bytes(info.FileId.Identifier)
    ))
}

#[cfg(unix)]
pub(crate) fn file_id(file: &fs::File) -> std::io::Result<String> {
    use std::os::unix::fs::MetadataExt;
    let info = file.metadata()?;
    Ok(format!("skill:{}:{}", info.dev(), info.ino()))
}

use crate::resources::inventory::{Entry, Project, Storage};
pub(crate) mod instructions;

// Only direct, physical child directories in the documented cache/profile layout.
fn children(root: &Path, path: &Path) -> Result<Vec<PathBuf>, IndexError> {
    if !path.try_exists()? {
        return Ok(vec![]);
    }
    if !path.canonicalize()?.starts_with(root) {
        return Err(IndexError::InvalidRoot);
    }
    let mut dirs = Vec::new();
    for item in fs::read_dir(path)? {
        let item = item?;
        if item.file_type()?.is_dir() {
            dirs.push(item.path());
        }
    }
    Ok(dirs)
}

struct ProjectSkillPath {
    target: PathBuf,
    source: PathBuf,
    storage: Storage,
}

fn registered_skill_paths(
    db: &rusqlite::Connection,
    project: &Project,
    relative: &str,
    flat: bool,
) -> Result<Vec<ProjectSkillPath>, IndexError> {
    let skills = Path::new(project.root()).join(relative);
    if !skills.try_exists()? {
        return Ok(Vec::new());
    }
    if skills.canonicalize()? != skills {
        return Err(IndexError::InvalidRoot);
    }
    let mut paths = Vec::new();
    for candidate in fs::read_dir(skills)? {
        let candidate = candidate?;
        if candidate.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let kind = candidate.file_type()?;
        let mut path = candidate.path();
        if kind.is_symlink() || kind.is_dir() && path.canonicalize()? != path {
            let (source, storage) = crate::library::project_source(db, project, &path)
                .map_err(|_| IndexError::InvalidRoot)?;
            path.push("SKILL.md");
            if path.canonicalize()? != source {
                return Err(IndexError::InvalidRoot);
            }
            paths.push(ProjectSkillPath {
                target: path,
                source,
                storage,
            });
            continue;
        }
        if kind.is_dir() {
            path.push("SKILL.md");
        } else if !(flat && kind.is_file() && path.extension().is_some_and(|ext| ext == "md")) {
            continue;
        }
        if !path.try_exists()? {
            continue;
        }
        if path.canonicalize()? != path {
            return Err(IndexError::InvalidRoot);
        }
        paths.push(ProjectSkillPath {
            target: path.clone(),
            source: path,
            storage: Storage::Native,
        });
    }
    Ok(paths)
}

pub fn local_inventory(
    db: &rusqlite::Connection,
    agent: &Agent,
    projects: &[Project],
) -> Result<Vec<Entry>, IndexError> {
    let root = Path::new(&agent.root);
    let mut rows = match agent.client {
        Client::Codex => {
            let mut rows = codex::mcp::scan(agent, projects)?;
            rows.extend(codex::project_skills(db, agent, projects)?);
            if agent.discovery == Discovery::DefaultHome && root.ends_with(".codex") {
                let index = root
                    .with_file_name(".agents")
                    .join("plugins/marketplace.json");
                if index.try_exists()? {
                    rows.extend(codex::plugins::catalog(agent, &index)?);
                }
            }
            let markets = children(root, &root.join("plugins/cache"))?;
            let plugin_settings =
                (!markets.is_empty()).then(|| codex::plugins::user_settings(agent));
            for market in markets {
                for name in children(root, &market)? {
                    for package in children(root, &name)? {
                        if package.join("plugin.json").try_exists()?
                            || package.join(".codex-plugin/plugin.json").try_exists()?
                        {
                            rows.push(codex::plugins::installed_plugin(
                                agent,
                                &package,
                                plugin_settings.as_ref(),
                            )?);
                        }
                    }
                }
            }
            rows
        }
        Client::ClaudeCode => {
            let user = (agent.discovery == Discovery::DefaultHome && root.ends_with(".claude"))
                .then(|| root.with_file_name(".claude.json"));
            let mut rows = claude::plugins::installed_plugins(agent, true)?;
            for market in claude::plugins::local_markets(agent)? {
                rows.extend(claude::plugins::catalog(agent, &market.index)?);
            }
            rows.extend(claude::mcp::scan(agent, user.as_deref(), projects)?);
            rows.extend(claude::project_skills(db, agent, projects)?);
            rows
        }
        Client::DeepSeekHarness => {
            let mut rows = harness::mcp::scan(agent, &root.join("cordis.patch.yml"))?;
            rows.extend(harness::project_skills(db, agent, projects)?);
            for profile in children(root, &root.join("profiles"))? {
                if profile.join("package.json").try_exists()? {
                    rows.extend(harness::plugins::installed_plugins(agent, &profile)?);
                }
                rows.extend(harness::mcp::scan(
                    agent,
                    &profile.join("cordis.patch.yml"),
                )?);
            }
            rows
        }
    };
    let mut owned = Vec::new();
    for plugin in &rows {
        if let Some(path) = plugin.plugin_manifest() {
            owned.extend(components::scan(agent, plugin, path)?);
        }
    }
    rows.extend(owned);
    Ok(rows)
}

// Revalidate only the selected installation or the native MCP configuration.
// A catalog or an unrelated broken package is not a source for this comparison.
pub(crate) fn comparison_entries(
    agent: &Agent,
    projects: &[Project],
    manifest: Option<&Path>,
    target: &Path,
) -> Result<Vec<Entry>, IndexError> {
    let root = Path::new(&agent.root);
    let Some(manifest) = manifest else {
        return match agent.client {
            Client::Codex => codex::mcp::scan(agent, projects),
            Client::ClaudeCode => {
                let user = (projects.is_empty()
                    && agent.discovery == Discovery::DefaultHome
                    && root.ends_with(".claude"))
                .then(|| root.with_file_name(".claude.json"));
                claude::mcp::scan(agent, user.as_deref(), projects)
            }
            Client::DeepSeekHarness => harness::mcp::scan(agent, target),
        };
    };
    let package = components::package_root(agent, manifest)?;
    let candidates = match agent.client {
        Client::Codex => vec![codex::plugins::installed_plugin(agent, package, None)?],
        Client::ClaudeCode => claude::plugins::installed_plugins(agent, false)?,
        Client::DeepSeekHarness => {
            let profile = package
                .ancestors()
                .find(|p| p.parent() == Some(root.join("profiles").as_path()))
                .ok_or(IndexError::InvalidRoot)?;
            harness::plugins::installed_plugins(agent, profile)?
        }
    };
    let plugin = candidates
        .into_iter()
        .find(|p| p.plugin_manifest() == Some(manifest))
        .ok_or(IndexError::NotFound)?;
    let mut rows = components::scan(agent, &plugin, manifest)?;
    rows.push(plugin);
    Ok(rows)
}

pub(crate) use components::package_root;
/// Line-oriented usage sources. Native Harness sessions have a separate stream decoder.
pub(crate) mod usage {
    use crate::{resources::Client, usage::ingest::*};
    use serde_json::Value as V;
    pub fn directory(client: Client) -> &'static str {
        match client {
            Client::ClaudeCode => "projects",
            _ => "sessions",
        }
    }
    pub use super::codex::usage::Rollout;
    pub fn parse(client: Client, line: &[u8], local: &str, rollout: &mut Rollout) -> DecodedLine {
        let Ok(v) = serde_json::from_slice::<V>(line) else {
            return DecodedLine::default();
        };
        let record = match client {
            Client::Codex => {
                let record = super::codex::usage::parse(&v, local, rollout);
                return DecodedLine {
                    activity: super::codex::usage::activity(&v, rollout),
                    turn: super::codex::usage::turn_event(&v, rollout, record.as_ref()),
                    record,
                    quota: super::codex::usage::quota(&v),
                };
            }
            Client::ClaudeCode => super::claude::usage::parse(&v, local),
            Client::DeepSeekHarness => super::harness::usage::parse(&v, local),
        };
        DecodedLine {
            record,
            ..Default::default()
        }
    }
    pub fn id(v: &V) -> Option<&str> {
        valid_id(v.as_str()?)
    }
    pub fn valid_id(s: &str) -> Option<&str> {
        Some(s).filter(|s| {
            !s.is_empty()
                && s.len() <= 200
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.:/".contains(&b))
        })
    }
    pub fn count(v: &V) -> Option<i64> {
        v.as_i64().filter(|n| *n >= 0)
    }
    // UTC epoch milliseconds or ISO UTC. No host timezone or local clock.
    pub fn time(v: &V) -> Option<i64> {
        if let Some(n) = count(v) {
            return (n <= 253_402_300_799_999).then_some(n);
        }
        let s = v.as_str()?.strip_suffix('Z')?;
        if !s.is_ascii() || s.len() < 19 {
            return None;
        }
        let (date, clock) = s.split_once('T')?;
        let mut d = date.split('-');
        let y: i64 = d.next()?.parse().ok()?;
        let m: usize = d.next()?.parse().ok()?;
        let day: i64 = d.next()?.parse().ok()?;
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let months = [
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if d.next().is_some()
            || !(1970..=9999).contains(&y)
            || !(1..=12).contains(&m)
            || !(1..=months[m - 1]).contains(&day)
        {
            return None;
        }
        let before = |n: i64| 365 * n + n / 4 - n / 100 + n / 400;
        let days = before(y - 1) - before(1969) + months[..m - 1].iter().sum::<i64>() + day - 1;
        let (hms, sub) = clock.split_once('.').unwrap_or((clock, ""));
        let mut parts = hms.split(':');
        let h: i64 = parts.next()?.parse().ok()?;
        let min: i64 = parts.next()?.parse().ok()?;
        let sec: i64 = parts.next()?.parse().ok()?;
        if parts.next().is_some()
            || !(0..24).contains(&h)
            || !(0..60).contains(&min)
            || !(0..60).contains(&sec)
            || !sub.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let ms = sub
            .bytes()
            .chain(std::iter::repeat(b'0'))
            .take(3)
            .fold(0, |a, b| a * 10 + i64::from(b - b'0'));
        Some((((days * 24 + h) * 60 + min) * 60 + sec) * 1000 + ms)
    }
    pub fn record(
        v: &V,
        session: &str,
        key: String,
        semantics: TokenSemantics,
        delta: Option<Tokens>,
        snapshot: Option<Tokens>,
    ) -> Option<SourceRecord> {
        let start = time(&v["request_started_at"]);
        let end = time(&v["request_ended_at"]);
        let first = time(&v["request_first_token_at"])
            .filter(|f| start.is_some_and(|s| s <= *f) && end.is_some_and(|e| *f < e));
        let span =
            |a: Option<i64>, b: Option<i64>| a.zip(b).and_then(|(a, b)| (b >= a).then_some(b - a));
        Some(SourceRecord {
            session_id: session.into(),
            legacy_key: None,
            record_key: serde_json::json!([session, key]).to_string(),
            occurred_at_ms: time(&v["timestamp"])?,
            model: id(&v["model"]).map(String::from),
            project_id: v["cwd"].as_str().map(Into::into),
            account_id: None,
            semantics,
            delta,
            snapshot,
            request_duration_ms: span(start, end),
            ttft_ms: span(start, first),
            generation_ms: span(first, end),
        })
    }
}
