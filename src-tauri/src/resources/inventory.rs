//! Local, static inventory. Client adapters supply evidence, never raw MCP values.
use super::*;
pub(super) mod comparison;
use crate::agents::read_skill_file;

#[derive(Serialize, Deserialize, Type, Clone, Copy, PartialEq, Debug)]
pub enum Origin {
    User,
    Custom,
    Project,
    Plugin,
    Builtin,
    CacheOnly,
    Unknown,
}
#[derive(Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Proof {
    SkillDirectory,
    Configuration,
    Manifest,
    InstallRecord,
    Marketplace,
    BuiltinList,
    CacheRecord,
}
#[derive(Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum Storage {
    Managed,
    Native,
    Cache,
}
#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq)]
pub enum ProjectProof {
    Registered,
    ClientRecord,
}
#[derive(Serialize, Deserialize, Type, Clone, Debug)]
pub struct Project {
    pub(crate) id: String,
    root: String,
    pub(crate) name: String,
    proof: ProjectProof,
    #[serde(skip)]
    verified: bool,
}
impl PartialEq for Project {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq)]
pub enum LocalScope {
    User,
    Project(Project),
    Unknown,
}
#[derive(Deserialize, Type)]
pub enum ScopeFilter {
    User,
    Project(String),
    Unknown,
}
#[derive(Serialize, Deserialize, Type)]
pub enum Transport {
    Stdio,
    Http,
    Sse,
    Unknown,
}
/// Only server-map member names, never a command, URL or property value.
#[derive(Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct McpKey(String, #[serde(skip)] bool);

impl McpKey {
    pub fn entries(
        servers: &serde_json::Map<String, serde_json::Value>,
    ) -> impl Iterator<Item = Result<(Self, &serde_json::Value), IndexError>> {
        servers.iter().map(|(name, definition)| {
            // Map keys are opaque. Client-specific name rules belong to the parser.
            if !definition.is_object() {
                return Err(IndexError::InvalidConfig);
            }
            Ok((Self(name.clone(), true), definition))
        })
    }
}

#[derive(Serialize, Deserialize, Type)]
pub enum Definition {
    Skill { name: String },
    Plugin { name: String },
    Catalog { key: String, name: String },
    Mcp { key: McpKey, transport: Transport },
}
/// A package's explicit local declaration, not the resolved effective or runtime state.
#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq)]
pub enum PluginSetting {
    Enabled,
    Disabled,
    Unspecified,
    Unavailable,
    Declared,
}

#[derive(Serialize, Deserialize, Type)]
pub struct PluginConfiguration {
    pub setting: PluginSetting,
    /// Identifier from the cache path or an unambiguous native installation receipt.
    pub market: Option<String>,
    pub cache_version: Option<String>,
    pub profile: Option<String>,
}

#[derive(Serialize, Deserialize, Type)]
pub struct Entry {
    binding_id: String,
    resource_id: String,
    instance_id: String,
    kind: ResourceKind,
    definition: Definition,
    scope: LocalScope,
    origin: Origin,
    proof: Proof,
    storage: Storage,
    path: String,
    target: String,
    version: Option<String>,
    // Retain only until the index transaction supplies its database key.
    #[serde(skip)]
    manifest_bytes: Option<Vec<u8>>,
    status: FileStatus,
    state: ConfigState,
    plugin_configuration: Option<PluginConfiguration>,
    owner_binding: Option<String>,
    favorite: bool,
    authored: bool,
}

impl LocalScope {
    fn project_id(&self) -> Option<&str> {
        match self {
            Self::Project(p) => Some(&p.id),
            _ => None,
        }
    }
}

// Adapter-only constructors are consumed by P2-4b. Never expose an IPC ingestion endpoint.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "Read-only adapter input for P2-4b")
)]
pub enum Effective {
    Complete(ConfigState),
    Incomplete,
}

impl Project {
    pub fn root(&self) -> &str {
        &self.root
    }

    fn registered(root: String) -> Result<Self, IndexError> {
        let name = path_text(Path::new(
            Path::new(&root)
                .file_name()
                .ok_or(IndexError::InvalidRoot)?,
        ))?;
        Ok(Self {
            id: format!("project:{}", digest(root.as_bytes())),
            root,
            name,
            verified: true,
            proof: ProjectProof::Registered,
        })
    }
}

/// Explicit registration command only. Discovery must use projects(), never register a scan candidate.
pub fn register_project(db: &Connection, path: &Path) -> Result<Project, IndexError> {
    if !path.is_absolute() || !path.metadata()?.is_dir() {
        return Err(IndexError::InvalidRoot);
    }
    let project = Project::registered(path_text(&path.canonicalize()?)?)?;
    db.execute(
        "INSERT INTO registered_projects(root) VALUES(?1) ON CONFLICT(root) DO NOTHING",
        [&project.root],
    )?;
    Ok(project)
}

pub fn projects(db: &Connection) -> Result<Vec<Project>, IndexError> {
    let mut stmt = db.prepare("SELECT root FROM registered_projects ORDER BY root")?;
    stmt.query_map([], |r| r.get::<_, String>(0))?
        .map(|root| Project::registered(root?))
        .collect()
}

pub struct Evidence {
    pub scope: LocalScope,
    pub origin: Origin,
    pub proof: Proof,
    pub storage: Storage,
    pub state: Effective,
}

impl Entry {
    pub(crate) fn catalog_name(&self) -> Option<&str> {
        match &self.definition {
            Definition::Catalog { name, .. } => Some(name),
            _ => None,
        }
    }

    pub(crate) fn plugin_manifest(&self) -> Option<&Path> {
        (self.kind == ResourceKind::Plugin).then(|| Path::new(&self.target))
    }

    pub fn new(
        instance: &str,
        path: &Path,
        evidence: Evidence,
        definition: Definition,
    ) -> Result<Self, IndexError> {
        Self::from_file(instance, path, evidence, definition, || {
            read_skill_file(path)
        })
    }

    pub(crate) fn project_skill(
        instance: &str,
        project: &Project,
        path: &Path,
        storage: Storage,
        file: crate::agents::SkillFile,
        name: Option<String>,
    ) -> Result<Self, IndexError> {
        let status = if name.is_some() {
            FileStatus::Normal
        } else {
            FileStatus::Invalid
        };
        let name = match name {
            Some(name) => name,
            None => path_text(Path::new(
                path.parent()
                    .and_then(Path::file_name)
                    .ok_or(IndexError::InvalidRoot)?,
            ))?,
        };
        let mut entry = Self::from_file(
            instance,
            path,
            Evidence {
                scope: LocalScope::Project(project.clone()),
                origin: Origin::Project,
                proof: Proof::SkillDirectory,
                storage,
                state: Effective::Incomplete,
            },
            Definition::Skill { name },
            || Ok(file),
        )?;
        entry.status = status;
        Ok(entry)
    }

    fn from_file(
        instance: &str,
        path: &Path,
        evidence: Evidence,
        definition: Definition,
        load: impl FnOnce() -> Result<crate::agents::SkillFile, IndexError>,
    ) -> Result<Self, IndexError> {
        let Evidence {
            scope,
            origin,
            proof,
            storage,
            state,
        } = evidence;
        if matches!(&scope, LocalScope::Project(p) if !p.verified) {
            return Err(IndexError::InvalidRoot);
        }
        if !path.is_absolute()
            || (origin == Origin::Project && scope.project_id().is_none())
            || (origin == Origin::Builtin && proof != Proof::BuiltinList)
            || (origin == Origin::CacheOnly
                && (proof != Proof::CacheRecord || storage != Storage::Cache))
        {
            return Err(IndexError::InvalidConfig);
        }
        let (kind, key) = match &definition {
            Definition::Skill { .. } => (ResourceKind::Skill, None),
            Definition::Plugin { .. }
                if matches!(proof, Proof::Manifest | Proof::InstallRecord) =>
            {
                (ResourceKind::Plugin, None)
            }
            Definition::Catalog { key, .. } if proof == Proof::Marketplace => {
                (ResourceKind::Catalog, Some(key))
            }
            Definition::Mcp { key, .. }
                if matches!(
                    (origin, proof),
                    (Origin::Plugin, Proof::Manifest | Proof::InstallRecord)
                        | (
                            Origin::User | Origin::Custom | Origin::Project | Origin::Unknown,
                            Proof::Configuration
                        )
                ) =>
            {
                (ResourceKind::Mcp, Some(&key.0))
            }
            _ => return Err(IndexError::InvalidConfig),
        };
        if kind == ResourceKind::Catalog
            && key.is_some_and(|s| {
                s.is_empty()
                    || s.chars().any(|c| c.is_control() || "${}@?=&".contains(c))
                    || s.contains("://")
            })
        {
            return Err(IndexError::InvalidConfig);
        }
        if matches!(&definition, Definition::Mcp{key, ..} if !key.1) {
            return Err(IndexError::InvalidConfig);
        }
        let file = load()?;
        let target = path_text(path)?;
        let scope_key = match &scope {
            LocalScope::User => "user",
            LocalScope::Unknown => "unknown",
            LocalScope::Project(p) => &p.id,
        };
        let resource_id = match kind {
            ResourceKind::Skill => file.id,
            ResourceKind::Plugin => format!("plugin:{}", file.id),
            ResourceKind::Mcp => {
                let loc = serde_json::to_vec(&(kind, file.id, key))?;
                format!("definition:{}", digest(&loc))
            }
            ResourceKind::Catalog => {
                let loc = serde_json::to_vec(&(kind, instance, scope_key, file.id, key))?;
                format!("definition:{}", digest(&loc))
            }
        };
        let binding_id = digest(&serde_json::to_vec(&(
            instance,
            scope_key,
            &resource_id,
            &target,
        ))?);
        let state = match state {
            Effective::Complete(v)
                if kind != ResourceKind::Catalog && scope != LocalScope::Unknown =>
            {
                v
            }
            _ => ConfigState::Unknown,
        };
        Ok(Self {
            binding_id,
            resource_id,
            instance_id: instance.into(),
            kind,
            definition,
            scope,
            origin,
            proof,
            storage,
            path: file.path,
            target,
            // A config digest can fingerprint credentials even without plaintext.
            version: (kind == ResourceKind::Skill).then_some(file.version),
            manifest_bytes: matches!(kind, ResourceKind::Plugin | ResourceKind::Catalog)
                .then_some(file.bytes),
            status: FileStatus::Normal,
            state,
            plugin_configuration: None,
            owner_binding: None,
            favorite: false,
            authored: false,
        })
    }
    pub(crate) fn with_plugin_configuration(mut self, configuration: PluginConfiguration) -> Self {
        debug_assert_eq!(self.kind, ResourceKind::Plugin);
        self.plugin_configuration = Some(configuration);
        self
    }

    pub fn owned_by(mut self, plugin: &Entry) -> Result<Self, IndexError> {
        if plugin.kind != ResourceKind::Plugin
            || !matches!(self.kind, ResourceKind::Skill | ResourceKind::Mcp)
            || self.instance_id != plugin.instance_id
            || self.scope != plugin.scope
            || !matches!(self.proof, Proof::Manifest | Proof::InstallRecord)
        {
            return Err(IndexError::InvalidConfig);
        }
        self.owner_binding = Some(plugin.binding_id.clone());
        self.binding_id = digest(&serde_json::to_vec(&(
            &self.binding_id,
            &plugin.binding_id,
        ))?);
        Ok(self)
    }
}

// One complete instance batch, in the caller's scan transaction.
pub fn replace(
    tx: &rusqlite::Transaction,
    instance: &str,
    entries: &[Entry],
) -> Result<(), Failure> {
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM agents WHERE id=?1)",
        [instance],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(IndexError::NotFound.at("Agent"));
    }
    let mut ids = Vec::new();
    let key = if entries.iter().any(|r| r.manifest_bytes.is_some()) {
        Some(crate::backup::token_key(tx).map_err(|e| IndexError::from(e).at("version.key"))?)
    } else {
        None
    };
    for row in entries {
        if let LocalScope::Project(p) = &row.scope
            && (!p.verified
                || !tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM registered_projects WHERE root=?1)",
                    [p.root()],
                    |r| r.get::<_, bool>(0),
                )?)
        {
            return Err(IndexError::InvalidRoot.at("Project"));
        }
        if matches!(&row.definition, Definition::Mcp{key, ..} if !key.1) {
            return Err(IndexError::InvalidConfig.at("MCP"));
        }
        if row.instance_id != instance
            || (row.origin == Origin::Plugin && row.owner_binding.is_none())
            || row.owner_binding.as_ref().is_some_and(|id| {
                !entries.iter().any(|p| {
                    p.binding_id == *id && p.kind == ResourceKind::Plugin && p.scope == row.scope
                })
            })
        {
            return Err(IndexError::InvalidConfig.at("Plugin"));
        }
        tx.execute(
            "INSERT INTO local_entries VALUES(?1,?2,?3,?4,?5)
 ON CONFLICT(id) DO UPDATE SET data=excluded.data WHERE data<>excluded.data",
            params![
                row.binding_id,
                row.resource_id,
                instance,
                row.owner_binding,
                if let Some(bytes) = &row.manifest_bytes {
                    let mut data = serde_json::to_value(row)?;
                    data["version"] =
                        crate::backup::version_token(key.as_ref().unwrap(), bytes).into();
                    data.to_string()
                } else {
                    serde_json::to_string(row)?
                }
            ],
        )?;
        ids.push(&row.binding_id);
    }
    tx.execute(
        "DELETE FROM local_entries WHERE agent=?1 AND id NOT IN (SELECT value FROM json_each(?2))",
        params![instance, serde_json::to_string(&ids)?],
    )?;
    Ok(())
}

#[derive(Default, Deserialize, Type)]
pub struct Query {
    pub kind: Option<ResourceKind>,
    pub scope: Option<ScopeFilter>,
    pub origin: Option<Origin>,
    pub instance: Option<String>,
    pub keyword: String,
    pub favorite: bool,
    pub authored: bool,
    pub offset: u32,
}
#[derive(Serialize, Type)]
pub struct InventoryPage {
    items: Vec<Entry>,
    next: Option<u32>,
}
#[derive(Serialize, Type)]
pub struct InventoryDetail {
    entry: Entry,
    owner: Option<Entry>,
    components: Vec<Entry>,
}

// The existing Skill snapshot remains authoritative. Project it without copying rows.
const INVENTORY: &str = r#"
WITH inventory(id,resource,agent,owner,data) AS (
 SELECT id,resource,agent,owner,data FROM local_entries
 UNION ALL
 SELECT b.id,s.id,b.agent,NULL,json_object(
 'binding_id',b.id,'resource_id',s.id,'instance_id',b.agent,'kind','Skill',
 'definition',json_object('Skill',json_object('name',s.data->>'name')),
 'scope','User','origin',b.data->>'source','proof','SkillDirectory','storage','Native',
 'path',s.data->>'path','target',b.data->>'target','version',s.data->>'version',
 'status',s.data->>'status','state',b.data->>'state','owner_binding',NULL)
 FROM bindings b JOIN skills s ON s.id=b.skill
 WHERE NOT EXISTS (
   SELECT 1 FROM local_entries l WHERE l.resource=s.id AND l.agent=b.agent
   AND l.data->>'kind'='Skill' AND l.data->>'scope'='User'
   AND l.data->>'target'=b.data->>'target'
 )
)
SELECT json_set(i.data,'$.favorite',json(CASE WHEN p.favorite THEN 'true' ELSE 'false' END),
 '$.authored',json(CASE WHEN p.authored THEN 'true' ELSE 'false' END))
FROM inventory i LEFT JOIN preferences p ON p.id=i.resource WHERE "#;

pub fn list(db: &Connection, q: Query) -> Result<InventoryPage, IndexError> {
    let origin = q.origin.map(serde_json::to_value).transpose()?;
    let kind = q.kind.map(serde_json::to_value).transpose()?;
    let scope = match q.scope {
        Some(ScopeFilter::User) => Some("User".into()),
        Some(ScopeFilter::Unknown) => Some("Unknown".into()),
        Some(ScopeFilter::Project(id)) => {
            if !id.starts_with("project:") {
                return Err(IndexError::InvalidRoot);
            }
            Some(id)
        }
        None => None,
    };
    let sql=format!("{INVENTORY}
 (CASE WHEN ?1 IS NULL THEN i.data->>'kind'<>'Catalog' ELSE i.data->>'kind'=?1 END)
 AND (CASE WHEN ?2 IS NULL THEN i.data->>'origin' NOT IN ('Builtin','CacheOnly') ELSE i.data->>'origin'=?2 END)
 AND (?3 IS NULL OR coalesce(json_extract(i.data,'$.scope.Project.id'),i.data->>'scope')=?3)
 AND (?4 IS NULL OR i.agent=?4) AND (NOT ?5 OR p.favorite) AND (NOT ?6 OR p.authored)
 AND instr(lower(coalesce(json_extract(i.data,'$.definition.Skill.name'),json_extract(i.data,'$.definition.Plugin.name'),
 json_extract(i.data,'$.definition.Mcp.key'),json_extract(i.data,'$.definition.Catalog.name'))),lower(?7))>0
 ORDER BY i.id LIMIT 51 OFFSET ?8");
    let mut items = records::<Entry>(
        db,
        &sql,
        params![
            kind.as_ref().and_then(|v| v.as_str()),
            origin.as_ref().and_then(|v| v.as_str()),
            scope,
            q.instance,
            q.favorite,
            q.authored,
            q.keyword.trim(),
            q.offset
        ],
    )?;
    let next = if items.len() > 50 {
        items.pop();
        Some(q.offset.checked_add(50).ok_or(IndexError::InvalidPage)?)
    } else {
        None
    };
    Ok(InventoryPage { items, next })
}
pub fn detail(db: &Connection, id: &str) -> Result<InventoryDetail, IndexError> {
    let read = |key: &str| {
        records::<Entry>(db, &format!("{INVENTORY} i.id=?1"), [key])?
            .pop()
            .ok_or(IndexError::NotFound)
    };
    let entry = read(id)?;
    let owner = entry.owner_binding.as_deref().map(read).transpose()?;
    let components = records::<Entry>(db, &format!("{INVENTORY} i.owner=?1 ORDER BY i.id"), [id])?;
    Ok(InventoryDetail {
        entry,
        owner,
        components,
    })
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Type)]
pub enum ProfileState {
    Satisfied,
    WouldChange,
    Conflict,
    Unsupported,
}

#[derive(Deserialize, Type)]
pub struct ProfileRequirement {
    pub binding_id: String,
    pub enabled: bool,
}

#[derive(Serialize, Type)]
pub struct ProfileImpact {
    pub binding_id: String,
    pub name: String,
    pub path: String,
    pub global: bool,
    pub state: ProfileState,
}

#[derive(Deserialize, Type)]
pub struct ProfileTemplateRequirement {
    pub document_id: String,
    pub template_ids: Vec<String>,
}

#[derive(Serialize, Type)]
pub struct ConfigurationProfile {
    pub resources: Vec<ProfileImpact>,
    pub template: Option<ProfileImpact>,
}

pub fn preview_profile(
    db: &Connection,
    project_id: &str,
    instance_id: &str,
    requirements: Vec<ProfileRequirement>,
    templates: Option<ProfileTemplateRequirement>,
) -> Result<ConfigurationProfile, IndexError> {
    let tx = db.unchecked_transaction()?;
    let project = super::documents::project(&tx, project_id)?;
    let agent = super::agents(&tx)?
        .into_iter()
        .find(|agent| agent.id == instance_id)
        .ok_or(IndexError::NotFound)?;
    if (requirements.is_empty() && templates.is_none()) || requirements.len() > 50 {
        return Err(IndexError::InvalidConfig);
    }
    let mut entries = Vec::new();
    let mut ids = std::collections::HashSet::new();
    for requirement in requirements {
        if !ids.insert(requirement.binding_id.clone()) {
            return Err(IndexError::InvalidConfig);
        }
        let row = detail(&tx, &requirement.binding_id)?.entry;
        if row.instance_id != agent.id
            || matches!(&row.scope, LocalScope::Project(scope) if scope.id != project.id)
        {
            return Err(IndexError::InvalidRoot);
        }
        let global = row.scope == LocalScope::User;
        let desired = if requirement.enabled {
            ConfigState::Enabled
        } else {
            ConfigState::Disabled
        };
        let state = if row.status != FileStatus::Normal || row.state == ConfigState::Unknown || row.scope == LocalScope::Unknown {
            ProfileState::Conflict
        } else if row.state == desired {
            ProfileState::Satisfied
        } else if row.kind == ResourceKind::Skill && global
            && agent.client == Client::Codex && row.owner_binding.is_none()
            && tx.query_row("SELECT EXISTS(SELECT 1 FROM bindings WHERE id=? OR (skill=? AND agent=? AND data->>'target'=?))",
                params![row.binding_id, row.resource_id, row.instance_id, row.target], |row| row.get::<_, bool>(0))?
        {
            ProfileState::WouldChange
        } else {
            ProfileState::Unsupported
        };
        let name = match row.definition {
            Definition::Skill { name }
            | Definition::Plugin { name }
            | Definition::Catalog { name, .. } => name,
            Definition::Mcp { key, .. } => key.0,
        };
        entries.push(ProfileImpact {
            binding_id: row.binding_id,
            name,
            path: row.target,
            global,
            state,
        });
    }
    let template = if let Some(requirement) = templates {
        use super::instruction_templates::{self, TemplateTrackingState};
        let target = super::documents::bound_target(&tx, project_id, &requirement.document_id)?;
        let versions = requirement
            .template_ids
            .into_iter()
            .map(|id| {
                let summary = instruction_templates::get(&tx, &id)?.summary;
                Ok((
                    instruction_templates::TemplateVersion {
                        id,
                        version: summary.version,
                    },
                    summary.title,
                ))
            })
            .collect::<Result<Vec<_>, IndexError>>()?;
        if versions.is_empty() || versions.len() > 16 {
            return Err(IndexError::InvalidConfig);
        }
        let (versions, names): (Vec<_>, Vec<_>) = versions.into_iter().unzip();
        let state = match super::documents::read(&tx, project_id, &requirement.document_id) {
            Ok(document) if !document.editable => ProfileState::Unsupported,
            Ok(document) => match document.template_tracking {
                Some(tracking)
                    if tracking.state == TemplateTrackingState::Current
                        && tracking.parts == versions =>
                {
                    ProfileState::Satisfied
                }
                Some(tracking)
                    if matches!(
                        tracking.state,
                        TemplateTrackingState::TargetChanged | TemplateTrackingState::MergeRequired
                    ) =>
                {
                    ProfileState::Conflict
                }
                _ => ProfileState::WouldChange,
            },
            Err(IndexError::Database) => return Err(IndexError::Database),
            Err(_) => ProfileState::Conflict,
        };
        Some(ProfileImpact {
            binding_id: requirement.document_id,
            name: names.join(" · "),
            path: target,
            global: false,
            state,
        })
    } else {
        None
    };
    tx.commit()?;
    Ok(ConfigurationProfile {
        resources: entries,
        template,
    })
}

#[cfg(test)]
mod tests;
