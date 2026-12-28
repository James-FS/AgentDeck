use super::write::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

#[derive(Clone, Copy, Serialize, Deserialize, Type, PartialEq, Debug)]
pub enum McpFormat {
    Toml,
    Json,
    Yaml,
}
use McpFormat::*;
#[derive(Serialize, Type, Debug)]
pub struct Issue {
    server: Option<u32>,
    field: &'static str,
    category: &'static str,
    line: Option<u32>,
}
fn issue(field: &'static str, category: &'static str) -> Issue {
    Issue {
        server: None,
        field,
        category,
        line: None,
    }
}
type Check<T> = Result<T, Issue>;
fn parse(fmt: McpFormat, input: &str) -> Check<Value> {
    let raw = input.strip_prefix('\u{feff}').unwrap_or(input);
    let syntax = |line| Issue {
        line,
        ..issue("document", "Syntax")
    };
    match fmt {
        Toml => toml::from_str(raw).map_err(|e| {
            syntax(e.span().map(|s| {
                1 + raw.as_bytes()[..s.start]
                    .iter()
                    .copied()
                    .filter(|b| *b == b'\n')
                    .count() as u32
            }))
        }),
        Json => serde_json::from_str(raw).map_err(|e| syntax(Some(e.line() as u32))),
        Yaml => yaml_serde::from_str::<yaml_serde::Value>(raw)
            .map_err(|e| syntax(e.location().map(|l| l.line() as u32)))
            .and_then(|v| serde_json::to_value(v).map_err(|_| syntax(None))),
    }
}
fn nonempty(v: &Value) -> bool {
    v.as_str().is_some_and(|s| !s.trim().is_empty())
}
fn servers(fmt: McpFormat, doc: &Value) -> Check<Vec<(String, String)>> {
    let mut result = vec![];
    if fmt == Yaml {
        let mut seen = HashSet::new();
        for (i, row) in doc
            .as_array()
            .ok_or(issue("rows", "ExpectedArray"))?
            .iter()
            .enumerate()
        {
            if !row.is_object() {
                return Err(issue("row", "ExpectedObject"));
            }
            if ["name", "id"].iter().any(|field| {
                row.get(*field)
                    .is_some_and(|v| !v.is_null() && !v.is_string())
            }) {
                return Err(issue("row", "ExpectedString"));
            }
            if row["name"] != "@deepseek-ai/dsh-mcp-client" {
                continue;
            }
            let name = row["config"]["serverName"]
                .as_str()
                .ok_or(issue("serverName", "Required"))?;
            if !nonempty(&row["id"]) || name.len() > 32 || name.contains('/') {
                return Err(issue("id", "InvalidRow"));
            }
            let key = format!("{}/{name}", row["id"].as_str().unwrap());
            if !seen.insert(key.clone()) {
                return Err(issue("id", "Duplicate"));
            }
            result.push((key, format!("/{i}/config")));
        }
    } else {
        let key = if fmt == Toml {
            "mcp_servers"
        } else {
            "mcpServers"
        };
        for name in doc[key]
            .as_object()
            .ok_or(issue(key, "ExpectedObject"))?
            .keys()
        {
            result.push((
                name.clone(),
                format!("/{key}/{}", name.replace('~', "~0").replace('/', "~1")),
            ))
        }
    }
    Ok(result)
}
fn server(fmt: McpFormat, key: &str, s: &Value) -> Check<()> {
    let name = if fmt == Yaml {
        key.rsplit('/').next().unwrap()
    } else {
        key
    };
    if name.trim().is_empty()
        || fmt != Toml
            && !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(issue("key", "InvalidName"));
    }
    if !s.is_object() {
        return Err(issue("server", "ExpectedObject"));
    }
    if fmt == Yaml && s.get("transport").is_none()
        || s.get("transport").is_some() && s.get("type").is_some() && s["type"] != s["transport"]
    {
        return Err(issue("transport", "InvalidTransport"));
    }
    let transport = match s.get("transport").or_else(|| s.get("type")) {
        Some(v) => v.as_str().ok_or(issue("transport", "ExpectedString"))?,
        None if s.get("url").is_some() => "http",
        None => "stdio",
    };
    match transport {
        "stdio" => {
            if !nonempty(&s["command"]) || s.get("url").is_some() {
                return Err(issue("command", "InvalidStdio"));
            }
        }
        "http" | "sse" | "streamable-http" => {
            let url = s["url"].as_str().ok_or(issue("url", "Required"))?;
            if s.get("command").is_some()
                || !(url.starts_with("http://") || url.starts_with("https://"))
                || url.contains('\\')
                || url
                    .split_once("://")
                    .is_some_and(|(_, host)| host.starts_with('/'))
                || url.chars().any(|c| c.is_whitespace() || c.is_control())
                || !tauri::Url::parse(url).is_ok_and(|u| u.has_host())
            {
                return Err(issue("url", "InvalidHttp"));
            }
        }
        _ => return Err(issue("transport", "Unsupported")),
    }
    if s.get("args")
        .is_some_and(|v| !v.as_array().is_some_and(|a| a.iter().all(Value::is_string)))
    {
        return Err(issue("args", "ExpectedStrings"));
    }
    for field in ["env", "headers", "http_headers", "env_http_headers"] {
        if s.get(field).is_some_and(|v| {
            !v.as_object()
                .is_some_and(|o| o.values().all(Value::is_string))
        }) {
            return Err(issue(field, "ExpectedStringMap"));
        }
    }
    if s.get("cwd").is_some_and(|v| !v.is_string()) {
        return Err(issue("cwd", "ExpectedString"));
    }
    if s.get("enabled").is_some_and(|v| !v.is_boolean()) {
        return Err(issue("enabled", "ExpectedBoolean"));
    }
    Ok(())
}
pub fn validate(fmt: McpFormat, text: &str) -> Vec<Issue> {
    validate_config(fmt, text, false)
}

pub(crate) fn validate_config(fmt: McpFormat, text: &str, allow_empty: bool) -> Vec<Issue> {
    let check = || -> Check<Vec<Issue>> {
        let doc = parse(fmt, text)?;
        if fmt == Toml && crate::agents::codex::validate_controls(text).is_err() {
            return Err(issue("skills", "InvalidControls"));
        }
        if allow_empty && fmt == Toml && doc.get("mcp_servers").is_none() {
            return Ok(vec![]);
        }
        let entries = servers(fmt, &doc)?;
        if !allow_empty && entries.is_empty() {
            return Err(issue("servers", "Required"));
        }
        Ok(entries
            .into_iter()
            .enumerate()
            .filter_map(|(i, (key, p))| {
                server(fmt, &key, doc.pointer(&p).unwrap())
                    .err()
                    .map(|e| Issue {
                        server: Some(i as u32 + 1),
                        ..e
                    })
            })
            .collect())
    };
    check().unwrap_or_else(|e| vec![e])
}
#[derive(Deserialize, Type)]
pub enum Edit {
    Raw(String),
    Command(String),
    Args(Vec<String>),
    Env(BTreeMap<String, String>),
    Cwd(String),
    Url(String),
    Headers(BTreeMap<String, String>),
    Enabled(bool),
    Transport(String),
}
#[derive(Serialize, Type)]
pub struct Meta {
    pub format: McpFormat,
    pub token: String,
}
pub fn format(path: &Path) -> Result<McpFormat, Error> {
    match path.extension().and_then(|s| s.to_str()) {
        Some("toml") => Ok(Toml),
        Some("json") => Ok(Json),
        Some("yaml" | "yml") => Ok(Yaml),
        _ => Err(Error::UnsupportedOperation),
    }
}
fn locate(fmt: McpFormat, doc: &Value, key: &str) -> Result<String, Error> {
    servers(fmt, doc)
        .map_err(|_| Error::InvalidConfig)?
        .into_iter()
        .find(|(k, _)| k == key)
        .map(|(_, p)| p)
        .ok_or(Error::InvalidConfig)
}
pub fn check(fmt: McpFormat, text: &str, key: &str) -> Result<(), Error> {
    if !validate(fmt, text).is_empty() {
        return Err(Error::InvalidConfig);
    }
    locate(
        fmt,
        &parse(fmt, text).map_err(|_| Error::InvalidConfig)?,
        key,
    )?;
    Ok(())
}

pub fn edit(fmt: McpFormat, old: &str, key: &str, change: &Edit) -> Result<String, Error> {
    use serde_json::json;
    let (field, value) = match change {
        Edit::Raw(_) => unreachable!(),
        Edit::Command(v) => ("command", json!(v)),
        Edit::Args(v) => ("args", json!(v)),
        Edit::Env(v) => ("env", json!(v)),
        Edit::Cwd(v) => ("cwd", json!(v)),
        Edit::Url(v) => ("url", json!(v)),
        Edit::Headers(v) => (
            if fmt == Toml {
                "http_headers"
            } else {
                "headers"
            },
            json!(v),
        ),
        Edit::Enabled(v) => ("enabled", json!(v)),
        Edit::Transport(v) => (if fmt == Json { "type" } else { "transport" }, json!(v)),
    };
    let mut expected = parse(fmt, old).map_err(|_| Error::InvalidConfig)?;
    let pointer = locate(fmt, &expected, key)?;
    let previous = expected
        .pointer_mut(&pointer)
        .unwrap()
        .as_object_mut()
        .ok_or(Error::InvalidConfig)?
        .insert(field.into(), value.clone())
        .ok_or(Error::UnsupportedOperation)?;
    if previous == value {
        return Ok(old.into());
    }
    let mut result = old.to_owned();
    if fmt == Toml {
        #[derive(Deserialize)]
        struct Config {
            mcp_servers: BTreeMap<String, BTreeMap<String, toml::Spanned<toml::Value>>>,
        }
        let raw = old.strip_prefix('\u{feff}').unwrap_or(old);
        let cfg: Config = toml::from_str(raw).map_err(|_| Error::InvalidConfig)?;
        let span = cfg.mcp_servers[key][field].span();
        let piece = &raw[span.clone()];
        if piece.contains('\n') || piece.starts_with('[') && previous.is_object() {
            return Err(Error::UnsupportedOperation);
        }
        let offset = old.len() - raw.len();
        let replacement = toml::Value::try_from(value)
            .map_err(|_| Error::InvalidConfig)?
            .to_string();
        result.replace_range(offset + span.start..offset + span.end, &replacement);
    } else {
        // Only accept a single local splice whose complete parsed document equals the requested edit.
        let label = if fmt == Json {
            format!("\"{field}\"")
        } else {
            field.to_owned()
        };
        for (i, _) in old.match_indices(&label) {
            let Some(tail) = old[i + label.len()..].trim_start().strip_prefix(':') else {
                continue;
            };
            let tail = tail.trim_start();
            let start = old.len() - tail.len();
            let len = if fmt == Json {
                let mut stream = serde_json::Deserializer::from_str(tail).into_iter::<Value>();
                if !matches!(stream.next(),Some(Ok(v)) if v==previous) {
                    continue;
                }
                stream.byte_offset()
            } else {
                let line = tail.lines().next().ok_or(Error::InvalidConfig)?;
                let fragment = line.split_once(" #").map_or(line, |(v, _)| v).trim_end();
                if !matches!(yaml_serde::from_str::<Value>(fragment),Ok(v) if v==previous) {
                    continue;
                }
                fragment.len()
            };
            let mut candidate = old.to_owned();
            candidate.replace_range(start..start + len, &value.to_string());
            if matches!(parse(fmt,&candidate),Ok(v) if v==expected) {
                return Ok(candidate);
            }
        }
        return Err(Error::UnsupportedOperation);
    }
    if !matches!(parse(fmt,&result),Ok(v) if v==expected) {
        return Err(Error::UnsupportedOperation);
    }
    Ok(result)
}

/// Locate a generated entry by both its bytes and its parsed structure.
pub(crate) fn managed_entry(
    fmt: McpFormat,
    old: &str,
    key: &str,
    piece: &str,
) -> Result<(std::ops::Range<usize>, String), Error> {
    check(fmt, old, key)?;
    let mut expected = parse(fmt, old).map_err(|_| Error::InvalidConfig)?;
    match fmt {
        Toml | Json => {
            let table = if fmt == Toml {
                "mcp_servers"
            } else {
                "mcpServers"
            };
            let generated = if fmt == Toml {
                piece.to_owned()
            } else {
                format!(r#"{{"mcpServers":{{{piece}}}}}"#)
            };
            let generated = parse(fmt, &generated).map_err(|_| Error::InvalidConfig)?;
            let entries = expected[table].as_object_mut().unwrap();
            if entries.remove(key).as_ref() != generated[table].get(key) {
                return Err(Error::UnsafeTarget);
            }
            if fmt == Toml && entries.is_empty() {
                expected.as_object_mut().unwrap().remove(table);
            }
        }
        Yaml => {
            let pointer = locate(fmt, &expected, key)?;
            let generated = parse(fmt, piece).map_err(|_| Error::InvalidConfig)?;
            let index: usize = pointer.split('/').nth(1).unwrap().parse().unwrap();
            if expected.as_array_mut().unwrap().remove(index) != generated[0] {
                return Err(Error::UnsafeTarget);
            }
        }
    }
    for (start, _) in old.match_indices(piece) {
        let end = start + piece.len();
        let prefix = &old[..start];
        let suffix = &old[end..];
        let range = if fmt == Json {
            if suffix.starts_with(',') {
                start..end + 1
            } else if prefix.ends_with(',') {
                start - 1..end
            } else {
                start..end
            }
        } else if prefix.ends_with('\n') {
            if suffix.starts_with("\r\n") {
                start..end + 2
            } else if suffix.starts_with('\n') {
                start..end + 1
            } else if suffix.is_empty() {
                start - if prefix.ends_with("\r\n") { 2 } else { 1 }..end
            } else {
                continue;
            }
        } else {
            continue;
        };
        let mut candidate = old.to_owned();
        candidate.replace_range(range, "");
        if matches!(parse(fmt, &candidate), Ok(doc) if doc == expected) {
            return Ok((start..end, candidate));
        }
    }
    Err(Error::UnsafeTarget)
}

#[cfg(test)]
mod tests;
