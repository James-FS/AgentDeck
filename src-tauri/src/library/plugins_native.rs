use super::*;
use resources::{Agent, Client};
use std::{io::Write, sync::Mutex};

mod targets;
#[cfg(test)]
mod tests;

static NATIVE_OPERATION: Mutex<()> = Mutex::new(());
#[derive(Serialize, Type, Debug)]
pub enum VersionEvidence {
    ManifestAndCacheDirectory,
    InstallRecordOnly,
    MarketplaceVersions,
}
#[derive(Serialize, Type, Debug)]
pub enum NativeAvailability {
    UnsupportedOperation,
    RequiresCli,
}
#[derive(Serialize, Type, Debug)]
pub struct PluginCapabilities {
    pub client: Client,
    pub catalog_entries: u32,
    pub installed_entries: u32,
    pub version_evidence: VersionEvidence,
    pub install: NativeAvailability,
    pub update: NativeAvailability,
    pub uninstall: NativeAvailability,
    pub reason: &'static str,
}
pub fn capabilities(db: &Connection, client: Client) -> Result<PluginCapabilities> {
    use NativeAvailability::{RequiresCli, UnsupportedOperation};
    let wire = serde_json::to_value(client).map_err(|_| Database)?;
    let (catalog_entries,installed_entries)=db.query_row("SELECT count(*) FILTER(WHERE e.data->>'kind'='Catalog' AND e.data->>'proof'='Marketplace'), count(*) FILTER(WHERE e.data->>'kind'='Plugin' AND e.data->>'proof' IN ('InstallRecord','Manifest') AND e.data->>'origin'<>'CacheOnly') FROM local_entries e JOIN agents a ON a.id=e.agent WHERE a.data->>'client'=?",[wire.as_str().unwrap()],|r|Ok((r.get(0)?,r.get(1)?)))?;
    let mut actions = Vec::new();
    for agent in resources::agents(db)
        .map_err(|_| Database)?
        .into_iter()
        .filter(|agent| agent.client == client)
    {
        for entry in targets::collect(&agent)? {
            actions.extend(entry.target.actions);
        }
    }
    let availability = |action| {
        if actions.contains(&action) {
            RequiresCli
        } else {
            UnsupportedOperation
        }
    };
    Ok(PluginCapabilities {
        client,
        catalog_entries,
        installed_entries,
        version_evidence: match client {
            Client::Codex => VersionEvidence::ManifestAndCacheDirectory,
            Client::ClaudeCode => VersionEvidence::InstallRecordOnly,
            Client::DeepSeekHarness => VersionEvidence::MarketplaceVersions,
        },
        install: availability(NativeAction::Install),
        update: availability(NativeAction::Update),
        uninstall: availability(NativeAction::Uninstall),
        reason: "Requires an eligible target and an explicitly selected native executable",
    })
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq)]
pub enum NativeAction {
    Install,
    Update,
    Uninstall,
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq)]
pub enum PluginState {
    Available,
    Installed,
    Uncertain,
}

#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq)]
pub struct NativeTarget {
    pub id: String,
    pub profile: Option<String>,
    pub version: Option<String>,
    pub state: PluginState,
    pub actions: Vec<NativeAction>,
}

#[derive(Serialize, Deserialize, Type, Debug, PartialEq)]
pub struct NativeRequest {
    pub instance_id: String,
    pub id: String,
    pub profile: Option<String>,
    pub action: NativeAction,
    pub executable: PathBuf,
}

#[derive(Serialize, Deserialize, Type, Debug, PartialEq)]
pub struct NativePlan {
    pub request: NativeRequest,
    target: NativeTarget,
    root: String,
    token: String,
}

#[derive(Serialize, Type, Debug, PartialEq)]
pub enum NativeOutcome {
    Applied,
    Unchanged,
    Unverified,
    Failed,
    TimedOut,
    LaunchFailed,
}

#[derive(Serialize, Type)]
pub struct NativeResult {
    pub outcome: NativeOutcome,
    pub backup_id: String,
    exit_code: Option<i32>,
    after: Option<PluginState>,
    pub index_refreshed: bool,
}

fn instance(db: &Connection, id: &str) -> Result<Agent> {
    resources::agents(db)
        .map_err(|_| Database)?
        .into_iter()
        .find(|agent| agent.id == id)
        .ok_or(NotFound)
}

pub fn list_targets(db: &Connection, instance_id: &str) -> Result<Vec<NativeTarget>> {
    let agent = instance(db, instance_id)?;
    Ok(targets::collect(&agent)?
        .into_iter()
        .map(|entry| entry.target)
        .collect())
}

fn selected(agent: &Agent, request: &NativeRequest) -> Result<Option<targets::Evidence>> {
    Ok(targets::collect(agent)?
        .into_iter()
        .find(|entry| entry.target.id == request.id && entry.target.profile == request.profile))
}

fn cli_path(client: Client, input: &Path) -> Result<PathBuf> {
    let name = match client {
        Client::Codex => "codex.exe",
        Client::ClaudeCode => "claude.exe",
        Client::DeepSeekHarness => "dsh.exe",
    };
    check(input)?;
    if !input.is_file()
        || !input
            .file_name()
            .is_some_and(|file| file.eq_ignore_ascii_case(name))
    {
        return Err(UnsafePath);
    }
    Ok(input.canonicalize()?)
}

fn configs(agent: &Agent, target: &NativeTarget) -> Vec<PathBuf> {
    let root = Path::new(&agent.root);
    match agent.client {
        Client::Codex => vec![root.join("config.toml")],
        Client::ClaudeCode => [
            "settings.json",
            "plugins/installed_plugins.json",
            "plugins/known_marketplaces.json",
        ]
        .map(|path| root.join(path))
        .into(),
        Client::DeepSeekHarness => {
            let profile = root
                .join("profiles")
                .join(target.profile.as_deref().unwrap());
            [
                "package.json",
                "pnpm-lock.yaml",
                "pnpm-workspace.yaml",
                "cordis.patch.yml",
            ]
            .map(|name| profile.join(name))
            .into()
        }
    }
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    if !exists(path)? {
        return Ok(None);
    }
    check(path)?;
    let file = fs::File::open(path)?;
    use std::io::Read;
    const LIMIT: u64 = 16 * 1024 * 1024;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(InvalidPackage);
    }
    Ok(Some(bytes))
}

// Keep the inspected Windows image read-only and non-replaceable through launch.
fn executable_image(path: &Path) -> Result<(fs::File, [u8; 32])> {
    use sha2::{Digest, Sha256};
    let mut open = fs::File::options();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
        };
        open.share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let mut file = open.open(path)?;
    let mut hash = Sha256::new();
    use std::io::Read;
    let mut chunk = [0u8; 65536];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        hash.update(&chunk[..n]);
    }
    Ok((file, hash.finalize().into()))
}

struct Prepared {
    _image: fs::File,
    agent: Agent,
    target: NativeTarget,
    plan_token: String,
    config: Vec<(PathBuf, Option<Vec<u8>>)>,
}

fn prepare(db: &Connection, request: &NativeRequest) -> Result<Prepared> {
    let agent = instance(db, &request.instance_id)?;
    let exe = cli_path(agent.client, &request.executable)?;
    let evidence = selected(&agent, request)?.ok_or(NotFound)?;
    if !evidence.target.actions.contains(&request.action) {
        return Err(Unsupported);
    }
    let key = backup::token_key(db).map_err(|_| BackupFailed)?;
    let mut paths = Vec::new();
    let mut config = Vec::new();
    for path in configs(&agent, &evidence.target) {
        let bytes = read(&path)?;
        paths.push((
            path.clone(),
            bytes
                .as_ref()
                .map(|value| backup::version_token(&key, value)),
        ));
        config.push((path, bytes));
    }
    for path in evidence.paths {
        let bytes = read(&path)?.ok_or(TargetDrift)?;
        paths.push((path, Some(backup::version_token(&key, &bytes))));
    }
    let (image, hash) = executable_image(&exe)?;
    let metadata = image.metadata()?;
    let data = serde_json::to_vec(&(
        request,
        &agent.root,
        &evidence.target,
        paths,
        identity(&exe)?,
        hash,
        metadata.len(),
        metadata.modified()?,
    ))
    .map_err(|_| InvalidPackage)?;
    Ok(Prepared {
        _image: image,
        agent,
        target: evidence.target,
        plan_token: backup::version_token(&key, &data),
        config,
    })
}

pub fn preview(db: &Connection, mut request: NativeRequest) -> Result<NativePlan> {
    let agent = instance(db, &request.instance_id)?;
    request.executable = cli_path(agent.client, &request.executable)?;
    let prepared = prepare(db, &request)?;
    Ok(NativePlan {
        request,
        target: prepared.target,
        root: prepared.agent.root,
        token: prepared.plan_token,
    })
}

fn snapshot(db: &Connection, files: &[(PathBuf, Option<Vec<u8>>)]) -> Result<String> {
    let id = random(db)?;
    let dir = backup::root(db)
        .map_err(|_| BackupFailed)?
        .join(format!("plugin-{id}"));
    fs::create_dir(&dir).map_err(|_| BackupFailed)?;
    backup::protect(&dir).map_err(|_| BackupFailed)?;
    let mut locations = Vec::new();
    for (path, bytes) in files {
        locations.push((path, bytes.is_some()));
        if let Some(bytes) = bytes {
            backup_file(&dir.join(path.file_name().ok_or(UnsafePath)?), bytes)?;
        }
    }
    let manifest = serde_json::to_vec(&locations).map_err(|_| BackupFailed)?;
    backup_file(&dir.join("files.json"), &manifest)?;
    Ok(format!("plugin-{id}"))
}

fn backup_file(destination: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(destination).map_err(|_| BackupFailed)?;
    backup::protect(destination).map_err(|_| BackupFailed)?;
    file.write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|_| BackupFailed)?;
    if fs::read(destination).map_err(|_| BackupFailed)? != bytes {
        return Err(BackupFailed);
    }
    Ok(())
}

fn command_args(client: Client, target: &NativeTarget, action: NativeAction) -> Vec<&str> {
    match (client, action) {
        (Client::ClaudeCode, _) => vec![
            "plugin",
            match action {
                NativeAction::Install => "install",
                NativeAction::Update => "update",
                NativeAction::Uninstall => "uninstall",
            },
            &target.id,
            "--scope",
            "user",
        ],
        (Client::Codex, NativeAction::Install) => vec!["plugin", "add", &target.id],
        (Client::Codex, NativeAction::Uninstall) => vec!["plugin", "remove", &target.id],
        (Client::DeepSeekHarness, NativeAction::Uninstall) => {
            vec![
                "plugin",
                "--profile",
                target.profile.as_deref().unwrap(),
                "remove",
                &target.id,
            ]
        }
        _ => unreachable!("only eligible actions reach the native command"),
    }
}

enum Run {
    Exit(i32),
    TimedOut,
    LaunchFailed,
}

fn run_native(executable: &Path, agent: &Agent, args: &[&str]) -> Run {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let mut command = Command::new(executable);
    let variable = match agent.client {
        Client::Codex => "CODEX_HOME",
        Client::ClaudeCode => "CLAUDE_CONFIG_DIR",
        Client::DeepSeekHarness => "DSH_HOME",
    };
    command
        .args(args)
        .env(variable, &agent.root)
        .current_dir(&agent.root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let Ok(mut child) = command.spawn() else {
        return Run::LaunchFailed;
    };
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Run::Exit(status.code().unwrap_or(-1)),
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(100)),
            result => {
                // Do not claim rollback or assume a child process has made no changes.
                let _terminated = child.kill().and_then(|()| child.wait());
                return if result.is_ok() {
                    Run::TimedOut
                } else {
                    Run::Exit(-1)
                };
            }
        }
    }
}

pub fn apply(db: &mut Connection, plan: &NativePlan, confirm: bool) -> Result<NativeResult> {
    if !confirm {
        return Err(ConfirmationRequired);
    }
    if cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some() {
        return Err(NativeCliIsolated);
    }
    let _operation = NATIVE_OPERATION.try_lock().map_err(|_| NativePluginBusy)?;
    apply_with(db, plan, run_native)
}

fn apply_with(
    db: &mut Connection,
    plan: &NativePlan,
    run: impl FnOnce(&Path, &Agent, &[&str]) -> Run,
) -> Result<NativeResult> {
    let prepared = prepare(db, &plan.request)?;
    if prepared.plan_token != plan.token
        || prepared.target != plan.target
        || prepared.agent.root != plan.root
    {
        return Err(TargetDrift);
    }
    let backup_id = snapshot(db, &prepared.config)?;
    if prepare(db, &plan.request)?.plan_token != plan.token {
        return Err(TargetDrift);
    }
    let args = command_args(prepared.agent.client, &prepared.target, plan.request.action);
    let execution = run(&plan.request.executable, &prepared.agent, &args);
    let observation = selected(&prepared.agent, &plan.request);
    let after = observation.as_ref().ok().and_then(|entry| match entry {
        Some(entry) => Some(entry.target.state),
        None if prepared.agent.client != Client::Codex => Some(PluginState::Available),
        None => None,
    });
    let verified = (|| -> Result<NativeOutcome> {
        let entry = observation?;
        let outcome = match (plan.request.action, after) {
            (NativeAction::Install, Some(PluginState::Installed)) => NativeOutcome::Applied,
            (NativeAction::Update, Some(PluginState::Installed)) => {
                let current = entry.unwrap().target.version;
                match (&prepared.target.version, current) {
                    (Some(before), Some(after)) if *before != after => NativeOutcome::Applied,
                    (Some(_), Some(_)) => NativeOutcome::Unchanged,
                    _ => NativeOutcome::Unverified,
                }
            }
            (NativeAction::Uninstall, Some(PluginState::Available)) => {
                if prepared.agent.client != Client::DeepSeekHarness
                    || targets::harness_removed(
                        Path::new(&prepared.agent.root),
                        prepared.target.profile.as_deref().unwrap(),
                        &prepared.target.id,
                    )?
                {
                    NativeOutcome::Applied
                } else {
                    NativeOutcome::Unverified
                }
            }
            _ => NativeOutcome::Unverified,
        };
        Ok(outcome)
    })();
    let (outcome, exit_code) = match execution {
        Run::Exit(0) => (verified.unwrap_or(NativeOutcome::Unverified), Some(0)),
        Run::Exit(code) => (NativeOutcome::Failed, Some(code)),
        Run::TimedOut => (NativeOutcome::TimedOut, None),
        Run::LaunchFailed => (NativeOutcome::LaunchFailed, None),
    };
    let index_refreshed = resources::refresh_registered(db).is_ok();
    Ok(NativeResult {
        outcome,
        backup_id,
        exit_code,
        after,
        index_refreshed,
    })
}
