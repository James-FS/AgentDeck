use super::*;
use resources::{
    Client,
    mcp_write::{self, McpFormat},
    write::{self, ManagedMcpRecord},
};
use serde_json::{Value, json};
#[derive(Debug, Serialize, Deserialize, Type, Clone, Copy, PartialEq)]
pub enum TemplateTransport {
    Stdio,
    Http,
    Sse,
}
#[derive(Debug, Serialize, Deserialize, Type, Clone)]
#[serde(deny_unknown_fields)]
pub struct McpTemplate {
    pub transport: TemplateTransport,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub url: Option<String>,
    pub required_env: Vec<String>,
    pub required_headers: Vec<String>,
}
#[derive(Debug, Serialize, Type)]
pub struct TemplatePreview {
    pub template_version: String,
    pub redacted_fragment: Option<String>,
    pub target_token: String,
    pub format: McpFormat,
    pub target_path: String,
    pub unsupported_fields: Vec<String>,
    pub server_name: String,
    pub transport: TemplateTransport,
    pub required_env: Vec<String>,
    pub required_headers: Vec<String>,
}
#[derive(Serialize, Type, Debug)]
pub enum TemplateError {
    Library(LibraryError),
    Write(write::Error),
    LossyConversionBlocked(Vec<String>),
    StalePreview,
}
impl From<LibraryError> for TemplateError {
    fn from(e: LibraryError) -> Self {
        Self::Library(e)
    }
}
impl From<write::Error> for TemplateError {
    fn from(e: write::Error) -> Self {
        Self::Write(e)
    }
}
type Outcome<T> = std::result::Result<T, TemplateError>;
fn key(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn variable(s: &str) -> bool {
    s.strip_prefix("${")
        .and_then(|v| v.strip_suffix('}'))
        .is_some_and(|v| key(v) && !v.contains('-'))
}
fn validate(t: &McpTemplate) -> Result<()> {
    use std::collections::HashSet;
    for names in [&t.required_env, &t.required_headers] {
        let mut seen = HashSet::new();
        for name in names {
            if !key(name) || !seen.insert(name.to_ascii_uppercase()) {
                return Err(InvalidPackage);
            }
        }
    }
    if t.required_env.iter().any(|k| k.contains('-')) {
        return Err(InvalidPackage);
    }
    match t.transport {
        TemplateTransport::Stdio => {
            let command = t.command.as_deref().ok_or(InvalidPackage)?;
            if !matches!(
                command,
                "node" | "npx" | "python" | "python3" | "uvx" | "uv" | "docker"
            ) && !variable(command)
                || t.args.iter().any(|a| {
                    !variable(a)
                        && !matches!(a.as_str(), "-y" | "-m" | "--stdio" | "run" | "--rm" | "-i")
                })
                || t.cwd.as_deref().is_some_and(|v| !variable(v))
                || t.url.is_some()
                || !t.required_headers.is_empty()
            {
                return Err(InvalidPackage);
            }
        }
        _ => {
            let raw = t.url.as_deref().ok_or(InvalidPackage)?;
            let url = tauri::Url::parse(raw).map_err(|_| InvalidPackage)?;
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
                || url.query().is_some()
                || url.fragment().is_some()
                || !matches!(url.path(), "/" | "/mcp" | "/sse")
                || raw.contains(['@', '\\'])
                || raw.chars().any(|c| c.is_whitespace() || c.is_control())
                || raw.contains("..")
                || raw.contains('%')
                || !raw.starts_with(&format!("{}://", url.scheme()))
                || t.command.is_some()
                || !t.args.is_empty()
                || t.cwd.is_some()
                || !t.required_env.is_empty()
            {
                return Err(InvalidPackage);
            }
        }
    }
    Ok(())
}
fn revision(key: &[u8; 32], bytes: &[u8]) -> String {
    backup::version_token(key, bytes).replace(':', "-")
}
fn read_version(db: &Connection, dir: &Path, v: &str) -> Result<McpTemplate> {
    valid(v)?;
    let file = dir.join(format!("{v}.json"));
    check(&file)?;
    let bytes = fs::read(file)?;
    if revision(&backup::read_key(&backup::location(db)?)?, &bytes) != v {
        return Err(TargetDrift);
    }
    let t = serde_json::from_slice(&bytes).map_err(|_| InvalidPackage)?;
    validate(&t)?;
    Ok(t)
}
pub fn load(db: &Connection, id: &str) -> Result<McpTemplate> {
    let i = item(db, id)?;
    if i.kind != "Mcp" {
        return Err(Unsupported);
    }
    read_version(db, &source(db, &i)?, &i.version)
}
pub fn save(
    db: &mut Connection,
    id: Option<&str>,
    expected: Option<&str>,
    t: McpTemplate,
) -> Result<LibraryItem> {
    validate(&t)?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let bytes = serde_json::to_vec(&t).map_err(|_| InvalidPackage)?;
    let key = if tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM library_items WHERE kind='Mcp')",
        [],
        |row| row.get::<_, bool>(0),
    )? {
        backup::read_key(&backup::location(&tx)?)?
    } else {
        backup::token_key(&tx)?
    };
    let version = revision(&key, &bytes);
    let (id, dir) = match (id, expected) {
        (Some(id), Some(previous)) => {
            let i = item(&tx, id)?;
            if i.kind != "Mcp" || i.version != previous {
                return Err(TargetDrift);
            }
            (id.to_owned(), source(&tx, &i)?)
        }
        (None, None) => {
            let id = random(&tx)?;
            let dir = ensure_root(&tx)?.join(&id);
            fs::create_dir(&dir)?;
            backup::protect(&dir)?;
            tx.execute("INSERT INTO library_items(id,name,kind,relative_path,origin,version,identity) VALUES(?,?,'Mcp',?,'Created',?,?)",params![id,format!("ad{}",&id[..24]),id,version,identity(&dir)?])?;
            (id, dir)
        }
        _ => return Err(InvalidPackage),
    };
    let file = dir.join(format!("{version}.json"));
    if !exists(&file)? {
        let mut f = fs::File::create_new(file)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    read_version(&tx, &dir, &version)?;
    tx.execute(
        "UPDATE library_items SET version=? WHERE id=?",
        params![version, id],
    )?;
    let result = item(&tx, &id)?;
    tx.commit()?;
    Ok(result)
}
fn unsupported(t: &McpTemplate, fmt: McpFormat) -> Vec<String> {
    let mut fields = vec![];
    if t.transport == TemplateTransport::Sse && fmt != McpFormat::Json {
        fields.push("transport.sse".into())
    }
    if t.cwd.is_some() && fmt != McpFormat::Toml {
        fields.push("cwd".into())
    }
    if fmt == McpFormat::Yaml && !t.required_headers.is_empty() {
        fields.push("headers".into())
    }
    fields
}
fn anchor(db: &Connection, instance: &str) -> Result<(String, PathBuf, McpFormat)> {
    let agent = resources::agents(db)
        .map_err(|_| Database)?
        .into_iter()
        .find(|a| a.id == instance)
        .ok_or(NotFound)?;
    let fmt = match agent.client {
        Client::Codex => McpFormat::Toml,
        Client::ClaudeCode => McpFormat::Json,
        Client::DeepSeekHarness => McpFormat::Yaml,
    };
    let mut rows=db.prepare("SELECT min(id),data->>'target' FROM local_entries WHERE agent=? AND owner IS NULL AND data->>'scope'='User' AND data->>'kind'='Mcp' AND data->>'origin'='User' AND data->>'proof'='Configuration' AND data->>'storage'='Native' GROUP BY data->>'target'")?;
    let mut rows = rows.query([instance])?;
    let first = rows.next()?.ok_or(Unsupported)?;
    let id = first.get(0)?;
    let path = PathBuf::from(first.get::<_, String>(1)?);
    if rows.next()?.is_some() || mcp_write::format(&path).map_err(|_| Unsupported)? != fmt {
        return Err(Unsupported);
    }
    check(&path)?;
    Ok((id, path, fmt))
}
pub fn preview(
    db: &Connection,
    id: &str,
    instance: &str,
    scope: Scope,
) -> Outcome<TemplatePreview> {
    if scope != Scope::User {
        return Err(LibraryError::Unsupported.into());
    }
    let i = item(db, id)?;
    if i.kind != "Mcp" {
        return Err(Unsupported.into());
    }
    let t = read_version(db, &source(db, &i)?, &i.version)?;
    let (binding, path, format) = anchor(db, instance)?;
    let meta = write::meta(db, &binding)?;
    let unsupported_fields = unsupported(&t, format);
    let redacted_fragment = if unsupported_fields.is_empty() {
        let mut safe = t.clone();
        if safe.url.is_some() {
            safe.url = Some("[REDACTED]".into())
        }
        if safe.command.is_some() {
            safe.command = Some("[REDACTED]".into())
        }
        Some(fragment(&safe, &i.name, format, "\n")?)
    } else {
        None
    };
    Ok(TemplatePreview {
        redacted_fragment,
        template_version: i.version,
        target_token: target_token(db, &path, &meta.token)?,
        target_path: text(&path)?.into(),
        format,
        unsupported_fields,
        server_name: i.name,
        transport: t.transport,
        required_env: t.required_env,
        required_headers: t.required_headers,
    })
}

fn fragment(t: &McpTemplate, name: &str, fmt: McpFormat, nl: &str) -> Result<String> {
    use McpFormat::*;
    let mut server = json!({});
    let stdio = t.transport == TemplateTransport::Stdio;
    let transport = match t.transport {
        TemplateTransport::Stdio => "stdio",
        TemplateTransport::Http if fmt == Yaml => "streamable-http",
        TemplateTransport::Http => "http",
        TemplateTransport::Sse => "sse",
    };
    if fmt != Toml {
        server[if fmt == Json { "type" } else { "transport" }] = json!(transport)
    }
    if stdio {
        server["command"] = json!(t.command);
        server["args"] = json!(t.args);
        if let Some(cwd) = &t.cwd {
            server["cwd"] = json!(cwd)
        }
        for k in &t.required_env {
            server["env"][k] = json!(format!("${{{k}}}"))
        }
    } else {
        server["url"] = json!(t.url);
        for k in &t.required_headers {
            let var = k.replace('-', "_").to_ascii_uppercase();
            if fmt == Toml {
                server["env_http_headers"][k] = json!(var)
            } else {
                server["headers"][k] = json!(format!("${{{var}}}"))
            }
        }
    }
    Ok(match fmt {
        Toml => {
            let mut block = format!("[mcp_servers.{name}]");
            for (k, v) in server.as_object().unwrap() {
                let value = toml::Value::try_from(v).map_err(|_| InvalidPackage)?;
                block.push_str(&format!("{nl}{k} = {value}"))
            }
            block
        }
        Json => format!("\"{name}\":{server}"),
        Yaml => {
            server["serverName"] = json!(name);
            format!(
                "- {}",
                json!({"id":name,"name":"@deepseek-ai/dsh-mcp-client","config":server})
            )
        }
    })
}
fn target_token(db: &Connection, path: &Path, config_token: &str) -> Result<String> {
    let value = format!("{config_token}:{}", text(path)?);
    Ok(backup::version_token(
        &backup::read_key(&backup::location(db)?)?,
        value.as_bytes(),
    ))
}

fn newline(text: &str) -> &str {
    if text.contains("\r\n") { "\r\n" } else { "\n" }
}

fn server_key(fmt: McpFormat, name: &str) -> String {
    if fmt == McpFormat::Yaml {
        format!("{name}/{name}")
    } else {
        name.into()
    }
}

fn compose(t: &McpTemplate, name: &str, fmt: McpFormat, old: &str) -> Result<String> {
    use McpFormat::*;
    let raw = old.strip_prefix('\u{feff}').unwrap_or(old);
    let nl = newline(old);
    let fresh = fragment(t, name, fmt, nl)?;
    match fmt {
        Toml | Yaml => Ok(if old.ends_with('\n') {
            format!("{old}{fresh}{nl}")
        } else {
            format!("{old}{nl}{fresh}")
        }),
        Json => {
            let mut expected: Value = serde_json::from_str(raw).map_err(|_| InvalidPackage)?;
            let part: Value =
                serde_json::from_str(&format!("{{{fresh}}}")).map_err(|_| InvalidPackage)?;
            if expected["mcpServers"].get(name).is_some() {
                return Err(TargetDrift);
            }
            expected["mcpServers"][name] = part[name].clone();
            for (pos, _) in old.match_indices("\"mcpServers\"") {
                let Some(tail) = old[pos + 12..].trim_start().strip_prefix(':') else {
                    continue;
                };
                let Some(tail) = tail.trim_start().strip_prefix('{') else {
                    continue;
                };
                let mut result = old.to_owned();
                result.insert_str(old.len() - tail.len(), &format!("{fresh},"));
                if matches!(serde_json::from_str::<Value>(result.trim_start_matches('\u{feff}')),Ok(v) if v==expected)
                {
                    return Ok(result);
                }
            }
            Err(Unsupported)
        }
    }
}

struct Association {
    id: String,
    version: String,
    instance: String,
    path: String,
}

fn splice(
    db: &Connection,
    item: &LibraryItem,
    version: &str,
    fmt: McpFormat,
    old: &str,
) -> Outcome<(std::ops::Range<usize>, String)> {
    let t = read_version(db, &source(db, item)?, version)?;
    let piece = fragment(&t, &item.name, fmt, newline(old))?;
    mcp_write::managed_entry(fmt, old, &server_key(fmt, &item.name), &piece)
        .map_err(|_| TargetDrift.into())
}

pub fn distribute(
    db: &mut Connection,
    id: &str,
    instance: &str,
    scope: Scope,
    version: &str,
    expected: &str,
    confirm: bool,
) -> Outcome<String> {
    if !confirm {
        return Err(ConfirmationRequired.into());
    }
    let plan = preview(db, id, instance, scope)?;
    if !plan.unsupported_fields.is_empty() {
        return Err(TemplateError::LossyConversionBlocked(
            plan.unsupported_fields,
        ));
    }
    if plan.template_version != version || plan.target_token != expected {
        return Err(TemplateError::StalePreview);
    }
    let i = item(db, id)?;
    let t = read_version(db, &source(db, &i)?, version)?;
    let (binding, path, fmt) = anchor(db, instance)?;
    let (meta, old) = write::read_mcp(db, &binding)?;
    if target_token(db, &path, &meta.token)? != expected {
        return Err(TemplateError::StalePreview);
    }
    let path_text = text(&path)?;
    let existing = db.query_row(
        "SELECT id,version,instance_id,entry_path FROM mcp_distributions WHERE library_item_id=? AND (entry_path=? OR instance_id=?)",
        params![id, path_text, instance],
        |r| Ok(Association { id: r.get(0)?, version: r.get(1)?, instance: r.get(2)?, path: r.get(3)? }),
    ).optional().map_err(LibraryError::from)?;
    let new_id = random(db)?;
    let (updated, record) = if let Some(a) = &existing {
        if a.instance != instance || a.path != path_text {
            return Err(TargetDrift.into());
        }
        let (range, _) = splice(db, &i, &a.version, fmt, &old)?;
        let fresh = fragment(&t, &i.name, fmt, newline(&old))?;
        let mut updated = old;
        updated.replace_range(range, &fresh);
        (
            updated,
            ManagedMcpRecord::Update {
                id: &a.id,
                previous: &a.version,
                version,
            },
        )
    } else {
        let updated = compose(&t, &i.name, fmt, &old)?;
        // A reversible splice also proves the entry did not replace any pre-existing one.
        let piece = fragment(&t, &i.name, fmt, newline(&old))?;
        let (_, without) =
            mcp_write::managed_entry(fmt, &updated, &server_key(fmt, &i.name), &piece)?;
        if without != old {
            return Err(TargetDrift.into());
        }
        (
            updated,
            ManagedMcpRecord::Insert {
                id: &new_id,
                template: id,
                instance,
                version,
            },
        )
    };
    mcp_write::check(fmt, &updated, &server_key(fmt, &i.name))?;
    Ok(write::apply(
        db,
        id,
        &meta.token,
        write::Change::ManagedMcp {
            path: &path,
            updated: &updated,
            record,
        },
    )?)
}

#[derive(Serialize, Type)]
pub struct RemovalPreview {
    pub target_path: String,
    pub server_name: String,
    pub target_token: String,
}

struct Removal {
    preview: RemovalPreview,
    config_token: String,
    updated: String,
    version: String,
}

fn removal(db: &Connection, id: &str) -> Outcome<Removal> {
    let (template, instance, entry, version): (String, String, String, String) = db.query_row(
        "SELECT library_item_id,instance_id,entry_path,version FROM mcp_distributions WHERE id=?",
        [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).optional().map_err(LibraryError::from)?.ok_or(NotFound)?;
    let path = Path::new(&entry);
    if !exists(path)? {
        return Err(NotFound.into());
    }
    let (binding, current_path, fmt) = anchor(db, &instance)?;
    if current_path != path {
        return Err(TargetDrift.into());
    }
    let (meta, old) = write::read_mcp(db, &binding)?;
    let i = item(db, &template)?;
    let (_, updated) = splice(db, &i, &version, fmt, &old)?;
    Ok(Removal {
        preview: RemovalPreview {
            target_token: target_token(db, path, &meta.token)?,
            target_path: entry,
            server_name: i.name,
        },
        config_token: meta.token,
        updated,
        version,
    })
}

pub fn preview_remove(db: &Connection, id: &str) -> Outcome<RemovalPreview> {
    Ok(removal(db, id)?.preview)
}

pub fn remove(db: &mut Connection, id: &str, expected: &str) -> Outcome<String> {
    let plan = removal(db, id)?;
    if plan.preview.target_token != expected {
        return Err(TemplateError::StalePreview);
    }
    Ok(write::apply(
        db,
        id,
        &plan.config_token,
        write::Change::ManagedMcp {
            path: Path::new(&plan.preview.target_path),
            updated: &plan.updated,
            record: ManagedMcpRecord::Remove {
                id,
                previous: &plan.version,
            },
        },
    )?)
}

pub(super) fn health(db: &Connection, d: &Distribution) -> Result<Option<HealthIssue>> {
    Ok(match removal(db, &d.id) {
        Ok(_) => None,
        Err(TemplateError::Library(Database) | TemplateError::Write(write::Error::Database)) => {
            return Err(Database);
        }
        Err(TemplateError::Library(NotFound)) => Some(HealthIssue::BrokenLink(d.id.clone())),
        Err(TemplateError::Library(TargetDrift)) => Some(HealthIssue::TargetDrift(d.id.clone())),
        Err(_) => Some(HealthIssue::InvalidReference(d.id.clone())),
    })
}
