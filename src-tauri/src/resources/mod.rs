pub mod compare;
pub mod documents;
pub mod instruction_templates;
pub mod inventory;
pub mod mcp_write;
pub mod search;
pub mod write;
use crate::agents::{self, codex};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Type)]
pub enum IndexError {
    PermissionDenied,
    InvalidRoot,
    InvalidConfig,
    Database,
    ReadFailed,
    NotFound,
    InvalidPage,
    StillLinked,
    StaleSkill,
    RestrictedPreview,
    InvalidSkillSearch,
    DocumentChanged,
    DocumentAlreadyBound,
    #[expect(
        dead_code,
        reason = "Retained in the published IPC error contract after all three adapters were connected"
    )]
    UnsupportedClient,
}
impl From<std::io::Error> for IndexError {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => Self::PermissionDenied,
            std::io::ErrorKind::NotFound => Self::NotFound,
            _ => Self::ReadFailed,
        }
    }
}
impl From<rusqlite::Error> for IndexError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
impl From<serde_json::Error> for IndexError {
    fn from(_: serde_json::Error) -> Self {
        Self::Database
    }
}
#[derive(Debug, Clone, Serialize, Type)]
pub struct Failure {
    pub kind: IndexError,
    pub context: String,
}
impl IndexError {
    pub fn at(self, context: impl Into<String>) -> Failure {
        Failure {
            kind: self,
            context: context.into(),
        }
    }
}
impl From<rusqlite::Error> for Failure {
    fn from(_: rusqlite::Error) -> Self {
        IndexError::Database.at("skills.db")
    }
}
impl From<serde_json::Error> for Failure {
    fn from(_: serde_json::Error) -> Self {
        IndexError::Database.at("skills.db")
    }
}
pub fn reference(value: &str) -> String {
    format!("#{}", &digest(value.as_bytes())[..12])
}
#[cfg(windows)]
pub(crate) fn same_entry(left: &Path, right: &Path) -> std::io::Result<bool> {
    use windows_sys::Win32::Globalization::{CSTR_EQUAL, CompareStringOrdinal};
    // Compare entry names only. Opening a normalized path can change the target
    // and resolving the file identity would merge separate hard-link controls.
    let wide = |p: &Path| -> std::io::Result<Vec<u16>> {
        let path = p
            .to_str()
            .ok_or(std::io::ErrorKind::InvalidData)?
            .replace('/', r"\");
        let normalized = match path.strip_prefix(r"\\?\") {
            Some(rest)
                if rest
                    .get(..4)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case(r"UNC\")) =>
            {
                format!(r"\\{}", &rest[4..])
            }
            Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.to_owned(),
            _ => path,
        };
        Ok(normalized.encode_utf16().collect())
    };
    let a = wide(left)?;
    let b = wide(right)?;
    // SAFETY: both UTF-16 buffers live through the call and have explicit lengths.
    let result =
        unsafe { CompareStringOrdinal(a.as_ptr(), a.len() as i32, b.as_ptr(), b.len() as i32, 1) };
    if result == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(result == CSTR_EQUAL)
}

#[cfg(unix)]
pub(crate) fn same_entry(left: &Path, right: &Path) -> std::io::Result<bool> {
    Ok(left == right)
}

pub fn path_text(p: &Path) -> Result<String, IndexError> {
    p.to_str().map(str::to_owned).ok_or(IndexError::InvalidRoot)
}
pub fn digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut hex = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Client {
    Codex,
    ClaudeCode,
    DeepSeekHarness,
}
impl Client {
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::ClaudeCode => "Claude Code",
            Self::DeepSeekHarness => "DeepSeek Harness",
        }
    }
    pub fn instance_id(self, canonical_root: &str) -> String {
        let prefix = match self {
            Self::Codex => "codex",
            Self::ClaudeCode => "claude-code",
            Self::DeepSeekHarness => "deepseek-harness",
        };
        format!("{prefix}:{canonical_root}")
    }
}

pub struct Registration {
    pub client: Client,
    pub root: PathBuf,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub enum ResourceKind {
    Skill,
    Plugin,
    Mcp,
    Catalog,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Discovery {
    Environment,
    DefaultHome,
    Manual,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Capability {
    ReadUserSkills,
    ReadSkillControls,
    /// Directory access is governed by the agent, independently of Skill configuration.
    AgentManagedSkillPermissions,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum FileStatus {
    Normal,
    Invalid,
    Missing,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum ConfigState {
    Enabled,
    Disabled,
    Unconfigured,
    Unknown,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Source {
    User,
    Custom,
    Builtin,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, PartialEq)]
pub enum Scope {
    User,
    Project(String),
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Management {
    Native,
    Managed,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Operation {
    Inspect,
}
#[derive(Serialize, Deserialize, Type, Clone)]
pub struct Agent {
    pub client: Client,
    pub id: String,
    pub name: String,
    pub root: String,
    pub discovery: Discovery,
    pub capabilities: Vec<Capability>,
}
#[derive(Serialize, Deserialize, Type)]
pub struct Binding {
    pub id: String,
    pub instance_id: String,
    pub target: String,
    pub source: Source,
    pub state: ConfigState,
    pub scope: Scope,
    pub management: Management,
    pub operations: Vec<Operation>,
}
#[derive(Serialize, Deserialize, Type)]
pub struct Summary {
    pub kind: ResourceKind,
    pub id: String,
    pub name: String,
    pub description: String,
    pub path: String,
    pub status: FileStatus,
    pub version: Option<String>,
    pub favorite: bool,
    pub authored: bool,
}
pub type SkillCache = HashMap<String, Summary>;

pub struct CodexCache(SkillCache);
impl CodexCache {
    pub fn get(&self, id: &str) -> Option<&Summary> {
        self.0.get(id)
    }
}
#[derive(Serialize)]
struct IndexedSummary<'a> {
    #[serde(flatten)]
    summary: &'a Summary,
    parser: Client,
}

// Only the digest and validated Skill path/enabled pairs are cached. Neither
// the source TOML nor unrelated configuration is persisted or sent over IPC.
#[derive(Serialize, Deserialize)]
struct IndexedAgent {
    #[serde(flatten)]
    agent: Agent,
    controls: Option<codex::Controls>,
}
#[derive(Serialize, Type)]
pub struct Detail {
    summary: Summary,
    bindings: Vec<Binding>,
}
#[derive(Deserialize, Type, Default)]
pub struct Filter {
    keyword: String,
    source: Option<Source>,
    instance: Option<String>,
    favorite: bool,
    authored: bool,
    offset: u32,
}
#[derive(Serialize, Type)]
pub struct Group {
    name: String,
    description: String,
    status: FileStatus,
    ids: Vec<String>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    copy_clients: HashMap<String, Vec<Client>>,
    clients: Vec<Client>,
}
#[derive(Serialize, Type)]
pub struct Page {
    items: Vec<Group>,
    next: Option<u32>,
}

fn records<T: serde::de::DeserializeOwned>(
    db: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<T>, IndexError> {
    let mut stmt = db.prepare(sql)?;
    stmt.query_map(args, |r| r.get::<_, String>(0))?
        .map(|s| Ok(serde_json::from_str(&s?)?))
        .collect()
}

pub fn agents(db: &Connection) -> Result<Vec<Agent>, IndexError> {
    records(db, "SELECT data FROM agents ORDER BY id", [])
}

pub fn discover(
    db: &Connection,
    home: PathBuf,
    environment: Option<PathBuf>,
    custom: Option<Registration>,
) -> Result<Vec<Agent>, Failure> {
    // Isolated tests must never inherit a real client path from the host.
    let override_root = |key: &str| {
        if cfg!(test)
            || (cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some())
        {
            None
        } else {
            std::env::var_os(key).map(PathBuf::from)
        }
    };
    discover_roots(
        db,
        &home,
        [
            environment,
            override_root("CLAUDE_CONFIG_DIR"),
            override_root("DSH_HOME"),
        ],
        custom,
    )
}
fn discover_roots(
    db: &Connection,
    home: &Path,
    roots: [Option<PathBuf>; 3],
    custom: Option<Registration>,
) -> Result<Vec<Agent>, Failure> {
    let known = agents(db).map_err(|e| e.at("skills.db"))?;
    let mut result = vec![];
    for ((client, default, key), selected) in [
        (Client::Codex, ".codex", "CODEX_HOME"),
        (Client::ClaudeCode, ".claude", "CLAUDE_CONFIG_DIR"),
        (Client::DeepSeekHarness, ".dsh", "DSH_HOME"),
    ]
    .into_iter()
    .zip(roots)
    {
        let (root, method, label) = match selected {
            Some(path) => (path, Discovery::Environment, key.to_owned()),
            None => (
                home.join(default),
                Discovery::DefaultHome,
                format!("~/{default}"),
            ),
        };
        if let Some(agent) = agents::discover(client, root, method).map_err(|e| e.at(label))? {
            result.push(agent);
        }
    }
    for Registration { client, root } in known
        .into_iter()
        .filter(|a| a.discovery == Discovery::Manual)
        .map(|a| Registration {
            client: a.client,
            root: PathBuf::from(a.root),
        })
        .chain(custom)
    {
        let label = format!("{} {}", client.name(), reference(&root.to_string_lossy()));
        let agent = agents::discover(client, root, Discovery::Manual)
            .map_err(|e| e.at(&label))?
            .ok_or_else(|| IndexError::InvalidRoot.at(label))?;
        if !result.iter().any(|a| a.id == agent.id) {
            result.push(agent)
        }
    }
    Ok(result)
}

pub fn initialize(
    db: &mut Connection,
    home: PathBuf,
    environment: Option<PathBuf>,
) -> Result<Vec<Agent>, Failure> {
    let initialized = |db: &Connection| -> Result<bool, Failure> {
        Ok(
            db.query_row("SELECT EXISTS(SELECT 1 FROM skill_snapshot)", [], |row| {
                row.get(0)
            })?,
        )
    };
    // Most listAgents calls only need the last committed snapshot. If this is
    // the first open, recheck under the writer lock before discovering roots.
    if initialized(db)? {
        return agents(db).map_err(|e| e.at("skills.db"));
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let result = if initialized(&tx)? {
        agents(&tx).map_err(|e| e.at("skills.db"))?
    } else {
        let result = discover(&tx, home, environment, None)?;
        write_snapshot(&tx, &result, ScanMode::Refresh)?;
        result
    };
    tx.commit()?;
    Ok(result)
}

pub fn rescan(
    db: &mut Connection,
    home: PathBuf,
    environment: Option<PathBuf>,
    custom: Option<Registration>,
    mode: ScanMode,
) -> Result<Vec<Agent>, Failure> {
    // Registration changes and watcher scans must read and publish one snapshot.
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let result = discover(&tx, home, environment, custom)?;
    write_snapshot(&tx, &result, mode)?;
    tx.commit()?;
    Ok(result)
}
pub fn refresh_registered(db: &mut Connection) -> Result<(), Failure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let current = agents(&tx).map_err(|e| e.at("agents"))?;
    write_snapshot(&tx, &current, ScanMode::Refresh)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
pub fn rebuild(db: &mut Connection, agents: Vec<Agent>) -> Result<(), Failure> {
    let tx = db.transaction()?;
    write_snapshot(&tx, &agents, ScanMode::Rebuild)?;
    tx.commit()?;
    Ok(())
}

#[cfg(test)]
pub fn refresh(db: &mut Connection, agents: &[Agent]) -> Result<(), Failure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    write_snapshot(&tx, agents, ScanMode::Refresh)?;
    tx.commit()?;
    Ok(())
}

pub enum ScanMode {
    Refresh,
    Rebuild,
}
fn write_snapshot(
    tx: &rusqlite::Transaction,
    agents: &[Agent],
    mode: ScanMode,
) -> Result<(), Failure> {
    let path_preferences: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM preferences p JOIN skills s ON p.id=s.id
          WHERE p.id='skill:' || (s.data->>'path'))",
        [],
        |row| row.get(0),
    )?;
    let cache = CodexCache(match mode {
        ScanMode::Rebuild => {
            // Check before deleting the only record of a cached token.
            if crate::backup::has_tokens(tx).map_err(|_| IndexError::Database.at("skills.db"))? {
                crate::backup::token_key(tx)
                    .map_err(|_| IndexError::ReadFailed.at("version.key"))?;
            }
            tx.execute_batch("DELETE FROM bindings;DELETE FROM skills;DELETE FROM agents;")?;
            SkillCache::new()
        }
        ScanMode::Refresh => records::<Summary>(
            tx,
            "SELECT data FROM skills WHERE data->>'parser'='Codex'",
            [],
        )
        .map_err(|e| e.at("skills.db"))?
        .into_iter()
        .map(|row| (row.id.clone(), row))
        .collect(),
    });
    // One physical summary: prefer Codex, then Claude, then Harness.
    // Break ties by instance ID and entry path, never by filesystem iteration.
    let mut ordered: Vec<_> = agents.iter().collect();
    ordered.sort_by_key(|a| {
        (
            match a.client {
                Client::Codex => 0,
                Client::ClaudeCode => 1,
                Client::DeepSeekHarness => 2,
            },
            &a.id,
        )
    });
    let mut seen = HashSet::new();
    let mut bindings = Vec::new();
    let projects = inventory::projects(tx).map_err(|e| e.at("registered_projects"))?;
    for agent in ordered {
        let previous: Option<String> = tx
            .query_row("SELECT data FROM agents WHERE id=?1", [&agent.id], |r| {
                r.get(0)
            })
            .optional()?;
        let cached = previous
            .map(|s| serde_json::from_str::<IndexedAgent>(&s))
            .transpose()?
            .and_then(|a| a.controls);
        let mut scan = agents::scan(tx, agent, cached, &cache)?;
        scan.entries.sort_by(|a, b| a.1.target.cmp(&b.1.target));
        let indexed = IndexedAgent {
            agent: agent.clone(),
            controls: scan.controls,
        };
        tx.execute(
            "INSERT INTO agents VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE data<>excluded.data",
            params![agent.id, serde_json::to_string(&indexed)?],
        )?;
        let local = agents::local_inventory(tx, agent, &projects).map_err(|e| {
            e.at(format!(
                "{} {} / inventory",
                agent.client.name(),
                reference(&agent.id)
            ))
        })?;
        inventory::replace(tx, &agent.id, &local)?;
        for (item, mut binding) in scan.entries {
            if tx.query_row("SELECT EXISTS(SELECT 1 FROM distributions WHERE instance_id=?1 AND entry_path=?2 AND expected_source_path=?3)",params![agent.id,Path::new(&binding.target).parent().unwrap().to_str(),Path::new(&item.path).parent().unwrap().to_str()],|r|r.get::<_,bool>(0))?{
 binding.management=Management::Managed;
 }
            if path_preferences {
                // Multiple v1 paths may point at one NTFS file. Retain both flags.
                let old = format!("skill:{}", item.path);
                tx.execute("INSERT INTO preferences SELECT ?1,favorite,authored FROM preferences WHERE id=?2
                    ON CONFLICT(id) DO UPDATE SET favorite=max(favorite,excluded.favorite),
                    authored=max(authored,excluded.authored)",params![item.id,old])?;
                tx.execute("DELETE FROM preferences WHERE id=?1", [old])?;
            }
            if seen.insert(item.id.clone()) {
                tx.execute(
                    "INSERT INTO skills VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE data<>excluded.data",
                    params![item.id, serde_json::to_string(&IndexedSummary{summary:&item,parser:agent.client})?],
                )?;
            }
            bindings.push(binding.id.clone());
            tx.execute(
                "INSERT INTO bindings VALUES(?1,?2,?3,?4)
                 ON CONFLICT(id) DO UPDATE SET skill=excluded.skill,agent=excluded.agent,data=excluded.data
                 WHERE skill<>excluded.skill OR agent<>excluded.agent OR data<>excluded.data",
                params![
                    binding.id,
                    item.id,
                    agent.id,
                    serde_json::to_string(&binding)?
                ],
            )?;
        }
    }
    tx.execute(
        "DELETE FROM bindings WHERE id NOT IN (SELECT value FROM json_each(?1))",
        [serde_json::to_string(&bindings)?],
    )?;
    tx.execute(
        "DELETE FROM skills WHERE NOT EXISTS (SELECT 1 FROM bindings b WHERE b.skill=skills.id)",
        [],
    )?;
    let ids: Vec<_> = agents.iter().map(|a| &a.id).collect();
    tx.execute(
        "DELETE FROM agents WHERE id NOT IN (SELECT value FROM json_each(?1))",
        [serde_json::to_string(&ids)?],
    )?;
    tx.execute(
        "DELETE FROM local_entries WHERE agent NOT IN (SELECT id FROM agents)",
        [],
    )?;
    tx.execute("INSERT OR IGNORE INTO skill_snapshot VALUES(1)", [])?;
    Ok(())
}

pub fn list(db: &Connection, filter: Filter) -> Result<Page, IndexError> {
    let source = filter
        .source
        .map(|s| serde_json::to_string(&s))
        .transpose()?;
    let mut stmt=db.prepare("
 SELECT s.data,json_group_array(DISTINCT json_array(s.id,a.data->>'client') ORDER BY s.id,a.data->>'client'),
 json_group_array(DISTINCT a.data->>'client' ORDER BY a.data->>'client')
 FROM skills s LEFT JOIN preferences p ON p.id=s.id
 JOIN bindings b ON b.skill=s.id JOIN agents a ON a.id=b.agent WHERE (?1 IS NULL OR b.agent=?1)
 AND (CASE WHEN ?2 IS NULL THEN b.data->>'source'!='Builtin' ELSE b.data->'source'=?2 END)
 AND (NOT ?3 OR p.favorite) AND (NOT ?4 OR p.authored)
 AND instr(lower((s.data->>'name')||' '||(s.data->>'description')),lower(?5))>0
 GROUP BY s.data->>'name', CASE WHEN s.data->>'status'='Normal' THEN s.data->>'version' ELSE s.id END
 ORDER BY s.data->>'name' COLLATE NOCASE,min(s.id) LIMIT 51 OFFSET ?6")?;
    let rows = stmt.query_map(
        params![
            filter.instance,
            source,
            filter.favorite,
            filter.authored,
            filter.keyword.trim(),
            filter.offset
        ],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        },
    )?;
    let mut items = vec![];
    for row in rows {
        let (data, associations, clients) = row?;
        let entries: Vec<(String, Client)> = serde_json::from_str(&associations)?;
        let mut ids = Vec::new();
        let mut copy_clients = HashMap::<String, Vec<Client>>::new();
        let multiple = entries.first().map(|e| &e.0) != entries.last().map(|e| &e.0);
        for (id, client) in entries {
            if ids.last() != Some(&id) {
                ids.push(id.clone());
            }
            if multiple {
                copy_clients.entry(id).or_default().push(client);
            }
        }
        let s: Summary = serde_json::from_str(&data)?;
        items.push(Group {
            name: s.name,
            description: s.description,
            status: s.status,
            ids,
            copy_clients,
            clients: serde_json::from_str(&clients)?,
        });
    }
    let next = if items.len() > 50 {
        items.pop();
        Some(
            filter
                .offset
                .checked_add(50)
                .ok_or(IndexError::InvalidPage)?,
        )
    } else {
        None
    };
    Ok(Page { items, next })
}
pub fn detail(db: &Connection, id: &str) -> Result<Detail, IndexError> {
    let (data, favorite, authored) = db
        .query_row(
            "SELECT s.data, coalesce(p.favorite,0), coalesce(p.authored,0)
         FROM skills s LEFT JOIN preferences p USING(id) WHERE s.id=?1",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(IndexError::NotFound)?;
    let mut summary: Summary = serde_json::from_str(&data)?;
    summary.favorite = favorite;
    summary.authored = authored;
    Ok(Detail {
        summary,
        bindings: records(
            db,
            "SELECT data FROM bindings WHERE skill=?1 ORDER BY id",
            [id],
        )?,
    })
}
#[derive(Serialize, Type)]
pub struct SkillPreview {
    text: String,
    entries: Vec<String>,
}

pub fn preview(db: &Connection, id: &str, version: &str) -> Result<SkillPreview, IndexError> {
    let item = detail(db, id)?.summary;
    let text = checked_skill_text(&item, version, u64::MAX)?;
    let path = Path::new(&item.path);
    let allowed = crate::library::portable::safe_text;
    let mut entries = vec![];
    if path
        .file_name()
        .is_some_and(|s| s.eq_ignore_ascii_case("SKILL.md"))
    {
        for entry in path.parent().unwrap().read_dir()? {
            let entry = entry?;
            let mut name = path_text(Path::new(&entry.file_name()))?;
            if name.starts_with('.') || !allowed(&name) {
                continue;
            }
            let ty = entry.file_type()?;
            if ty.is_dir() {
                name.push('/')
            } else if !ty.is_file() {
                continue;
            }
            entries.push(name);
        }
        entries.sort();
    }
    Ok(SkillPreview { text, entries })
}

fn checked_skill_text(item: &Summary, version: &str, max_bytes: u64) -> Result<String, IndexError> {
    if item.version.as_deref() != Some(version) {
        return Err(IndexError::StaleSkill);
    }
    let path = Path::new(&item.path);
    crate::backup::check(path)?;
    let file = agents::read_skill_file_bounded(path, max_bytes)?;
    if file.id != item.id || file.version != version {
        return Err(IndexError::StaleSkill);
    }
    let text = String::from_utf8(file.bytes).map_err(|_| IndexError::InvalidConfig)?;
    if !crate::library::portable::safe_text(&text) {
        return Err(IndexError::RestrictedPreview);
    }
    Ok(text)
}

#[derive(Deserialize, Type)]
pub enum RegistrationChange {
    RemoveAgent(String),
    RemoveProject(String),
}

pub fn register_project(db: &mut Connection, root: &Path) -> Result<inventory::Project, Failure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let project = inventory::register_project(&tx, root).map_err(|e| e.at("register_project"))?;
    let current = agents(&tx).map_err(|e| e.at("agents"))?;
    write_snapshot(&tx, &current, ScanMode::Refresh)?;
    tx.commit()?;
    Ok(project)
}

pub fn unregister(db: &mut Connection, change: RegistrationChange) -> Result<(), Failure> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut current = agents(&tx).map_err(|e| e.at("agents"))?;

    match change {
        RegistrationChange::RemoveAgent(id) => {
            let i = current
                .iter()
                .position(|a| a.id == id && a.discovery == Discovery::Manual)
                .ok_or_else(|| IndexError::NotFound.at("manual registration"))?;
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM distributions WHERE instance_id=?1
                    UNION ALL SELECT 1 FROM mcp_distributions WHERE instance_id=?1)",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(IndexError::StillLinked.at(reference(&id)));
            }
            current.remove(i);
        }
        RegistrationChange::RemoveProject(root) => {
            let id = format!("project:{}", digest(root.as_bytes()));
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM distributions WHERE scope=?)",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(IndexError::StillLinked.at(id));
            }
            if tx.execute("DELETE FROM registered_projects WHERE root=?", [root])? == 0 {
                return Err(IndexError::NotFound.at("project"));
            }
        }
    }
    write_snapshot(&tx, &current, ScanMode::Refresh)?;
    tx.commit()?;
    Ok(())
}

pub fn preference(
    db: &Connection,
    id: &str,
    favorite: bool,
    authored: bool,
) -> Result<(), IndexError> {
    if db.execute(
        "INSERT OR REPLACE INTO preferences SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM skills WHERE id=?1 UNION ALL SELECT 1 FROM local_entries WHERE resource=?1 AND data->>'kind'<>'Catalog')",
        params![id, favorite, authored],
    )? == 0
    {
        return Err(IndexError::NotFound);
    }
    Ok(())
}
#[cfg(test)]
mod tests;
