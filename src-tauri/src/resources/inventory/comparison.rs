use super::*;
mod private;
use private::Private;

// Only indexed, typed fields may cross this boundary. A server locator is
// checked through resource/binding identity, never copied from config values.
#[derive(Serialize)]
enum StaticPart<'a> {
    Manifest {
        path: String,
        sha256: &'a str,
    },
    Skill {
        path: String,
        sha256: &'a str,
    },
    Mcp {
        path: Option<String>,
        transport: &'a Transport,
        settings: &'static str,
    },
}

fn projection<'a>(
    entry: &'a Entry,
    entries: impl Iterator<Item = &'a Entry>,
    agent: &Agent,
) -> Result<String, IndexError> {
    if let Definition::Mcp { transport, .. } = &entry.definition {
        return Ok(serde_json::to_string(&StaticPart::Mcp {
            path: None,
            transport,
            settings: "[REDACTED]",
        })?);
    }
    let manifest = entry.plugin_manifest().ok_or(IndexError::InvalidConfig)?;
    let root = agents::package_root(agent, manifest)?;
    let relative = |item: &Entry| {
        path_text(
            Path::new(&item.target)
                .strip_prefix(root)
                .map_err(|_| IndexError::InvalidRoot)?,
        )
    };
    let mut lines = vec![serde_json::to_string(&StaticPart::Manifest {
        path: relative(entry)?,
        sha256: entry.version.as_deref().ok_or(IndexError::InvalidConfig)?,
    })?];
    for child in
        entries.filter(|item| item.owner_binding.as_deref() == Some(entry.binding_id.as_str()))
    {
        let path = relative(child)?;
        let part = match &child.definition {
            Definition::Skill { .. } => StaticPart::Skill {
                path,
                sha256: child.version.as_deref().ok_or(IndexError::InvalidConfig)?,
            },
            Definition::Mcp { transport, .. } => StaticPart::Mcp {
                path: Some(path),
                transport,
                settings: "[REDACTED]",
            },
            _ => return Err(IndexError::InvalidConfig),
        };
        lines.push(serde_json::to_string(&part)?);
    }
    lines.sort();
    Ok(lines.join("\n"))
}

pub(in crate::resources) fn projections(
    db: &Connection,
    id: &str,
) -> Result<(String, String, Private), IndexError> {
    let rows = records::<Entry>(
        db,
        "SELECT data FROM local_entries WHERE resource=?1 ORDER BY id",
        [id],
    )?;
    let entry = rows.first().ok_or(IndexError::NotFound)?;
    if rows
        .iter()
        .any(|row| row.target != entry.target || row.owner_binding != entry.owner_binding)
    {
        // The two-ID request cannot select between different package locations.
        return Err(IndexError::InvalidConfig);
    }
    let agent = records::<Agent>(
        db,
        "SELECT data FROM agents WHERE id=?1",
        [&entry.instance_id],
    )?
    .pop()
    .ok_or(IndexError::NotFound)?;
    let projects = match &entry.scope {
        LocalScope::Project(project) => vec![
            projects(db)?
                .into_iter()
                .find(|p| p == project)
                .ok_or(IndexError::InvalidRoot)?,
        ],
        LocalScope::User => vec![],
        LocalScope::Unknown => return Err(IndexError::InvalidRoot),
    };
    let parts = records::<Entry>(
        db,
        "SELECT data FROM local_entries WHERE owner=?1",
        [&entry.binding_id],
    )?;
    let indexed = projection(entry, parts.iter(), &agent)?;
    // Recheck installation records, owner edges and physical definition IDs
    // through the same bounded static adapters used for refresh. No DB writes.
    let owner = entry
        .owner_binding
        .as_deref()
        .map(|binding| detail(db, binding))
        .transpose()?;
    let manifest = match &owner {
        Some(parent) => Some(
            parent
                .entry
                .plugin_manifest()
                .ok_or(IndexError::InvalidConfig)?,
        ),
        None => entry.plugin_manifest(),
    };
    let mut fresh =
        agents::comparison_entries(&agent, &projects, manifest, Path::new(&entry.target))?;
    let index = fresh
        .iter()
        .position(|e| {
            e.binding_id == entry.binding_id
                && e.resource_id == id
                && e.proof == entry.proof
                && e.origin == entry.origin
        })
        .ok_or(IndexError::NotFound)?;
    let current = &mut fresh[index];
    if let Some(bytes) = &current.manifest_bytes {
        let key = crate::backup::read_key(&crate::backup::location(db)?)?;
        current.version = Some(crate::backup::version_token(&key, bytes));
    }
    let current = &fresh[index];
    Ok((
        indexed,
        projection(current, fresh.iter(), &agent)?,
        private::read(current, &agent)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{
        self,
        compare::{CompareError, CompareSide, compare},
    };
    use std::fs;

    const SECRET: &str = "NATIVE_COMPARE_PRIVATE_SENTINEL";
    fn check_safe(data: &[u8]) {
        for value in [
            SECRET,
            "NEVER_LAUNCH",
            "example.invalid",
            "NATIVE_SECOND_SECRET",
        ] {
            let hash = digest(value.as_bytes());
            assert!(!data.windows(hash.len()).any(|w| w == hash.as_bytes()));
            assert!(
                !data
                    .windows(value.len())
                    .any(|chunk| chunk == value.as_bytes())
            );
        }
    }

    fn ids(db: &Connection, kind: &str) -> Vec<String> {
        db.prepare("SELECT resource FROM local_entries WHERE data->>'kind'=?1 ORDER BY data->>'target',resource").unwrap()
            .query_map([kind],|r|r.get(0)).unwrap().collect::<Result<Vec<_>,_>>().unwrap()
    }

    #[test]
    fn native_compare_plugins_requires_install_and_tracks_declared_files() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let root = home.join(".claude/plugins");
        let mut installs = serde_json::Map::new();
        for name in ["a", "b"] {
            let package = root.join("cache/local/sample").join(name);
            fs::create_dir_all(package.join(".claude-plugin")).unwrap();
            fs::create_dir_all(package.join("skills/demo")).unwrap();
            fs::write(
                package.join(".claude-plugin/plugin.json"),
                r#"{"name":"sample","skills":"./skills","mcpServers":"./.mcp.json"}"#,
            )
            .unwrap();
            fs::write(
                package.join("skills/demo/SKILL.md"),
                format!("---\nname: demo\ndescription: fixture\n---\n{name} {SECRET}"),
            )
            .unwrap();
            fs::write(package.join(".mcp.json"),serde_json::json!({"mcpServers":{"fixture":{"command":"NEVER_LAUNCH","env":{"TOKEN":SECRET}}}}).to_string()).unwrap();
            installs.insert(
                format!("sample@{name}"),
                serde_json::json!([{"scope":"user","installPath":package}]),
            );
        }
        let index = root.join("installed_plugins.json");
        fs::write(
            &index,
            serde_json::json!({"version":2,"plugins":installs}).to_string(),
        )
        .unwrap();
        fs::create_dir_all(home.join(".codex/skills")).unwrap();
        fs::create_dir_all(home.join(".agents/plugins")).unwrap();
        fs::write(
            home.join(".agents/plugins/marketplace.json"),
            r#"{"plugins":[{"name":"entry","source":{"path":"./entry"}}]}"#,
        )
        .unwrap();
        let dbfile = home.join("index.db");
        let mut db = crate::storage::open(&dbfile).unwrap();
        resources::initialize(&mut db, home.into(), None).unwrap();
        let plugins = ids(&db, "Plugin");
        assert_eq!(plugins.len(), 2);
        let (a, b) = (&plugins[0], &plugins[1]);
        let count = db.total_changes();
        let diff = serde_json::to_vec(&compare(&db, a, b).unwrap()).unwrap();
        check_safe(&diff);
        assert!(std::str::from_utf8(&diff).unwrap().contains("SKILL.md"));
        let catalog = ids(&db, "Catalog");
        assert!(matches!(
            compare(&db, &catalog[0], b),
            Err(CompareError::UnsupportedKind(CompareSide::Left))
        ));
        let skill = root.join("cache/local/sample/a/skills/demo/SKILL.md");
        fs::write(&skill, "---\nname: demo\ndescription: changed\n---").unwrap();
        assert!(matches!(
            compare(&db, a, b),
            Err(CompareError::Changed {
                side: CompareSide::Left,
                ..
            })
        ));
        fs::write(index, r#"{"version":2,"plugins":{}}"#).unwrap();
        assert!(matches!(
            compare(&db, a, b),
            Err(CompareError::Source {
                kind: IndexError::NotFound,
                ..
            })
        ));
        assert_eq!(count, db.total_changes());
        drop(db);
        check_safe(&fs::read(dbfile).unwrap());
    }

    #[test]
    fn native_compare_mcp_redacts_toml_json_yaml_values_and_errors() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        for dir in [".codex", ".claude/skills", ".dsh"] {
            fs::create_dir_all(home.join(dir)).unwrap();
        }
        let toml = home.join(".codex/config.toml");
        let config = format!(
            "[mcp_servers.service]\ncommand='NEVER_LAUNCH'\nargs=['{SECRET}']\nenv={{TOKEN='{SECRET}'}}\n"
        );
        fs::write(&toml, &config).unwrap();
        let json = home.join(".claude.json");
        fs::write(&json,serde_json::json!({"mcpServers":{"service":{"type":"http","url":"https://example.invalid","headers":{"Authorization":SECRET}}}}).to_string()).unwrap();
        let yaml = home.join(".dsh/cordis.patch.yml");
        fs::write(&yaml,format!("- id: row\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: service\n    transport: stdio\n    command: NEVER_LAUNCH\n    env:\n      SECRET: {SECRET}\n")).unwrap();
        let dbfile = home.join("index.db");
        let mut db = crate::storage::open(&dbfile).unwrap();
        resources::initialize(&mut db, home.into(), None).unwrap();
        let rows = ids(&db, "Mcp");
        assert_eq!(rows.len(), 3);
        let count = db.total_changes();
        let serialized = |a, b| serde_json::to_vec(&compare(&db, a, b)).unwrap();
        let first = serialized(&rows[0], &rows[1]);
        check_safe(&first);
        let text = std::str::from_utf8(&first).unwrap();
        assert!(text.contains("REDACTED") && text.contains("Http") && text.contains("Stdio"));
        check_safe(&serialized(&rows[0], &rows[2]));
        fs::write(&toml, config.replace(SECRET, "NATIVE_SECOND_SECRET")).unwrap();
        check_safe(&serialized(&rows[0], &rows[1]));
        fs::write(
            &toml,
            format!("[mcp_servers.service]\nurl='https://example.invalid/{SECRET}'"),
        )
        .unwrap();
        assert!(matches!(
            compare(&db, &rows[0], &rows[1]),
            Err(CompareError::Changed { .. })
        ));
        check_safe(&serialized(&rows[0], &rows[1]));
        fs::write(
            &toml,
            format!("[mcp_servers.service]\ncommand = {SECRET} !!!"),
        )
        .unwrap();
        assert!(matches!(
            compare(&db, &rows[0], &rows[1]),
            Err(CompareError::Source {
                kind: IndexError::InvalidConfig,
                ..
            })
        ));
        check_safe(&serialized(&rows[0], &rows[1]));
        assert_eq!(count, db.total_changes());
        drop(db);
        check_safe(&fs::read(dbfile).unwrap());
    }

    #[test]
    fn native_compare_checks_bundle_owner_and_codex_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let codex = home.join(".codex/plugins/cache/local/sample/1");
        let profile = home.join(".dsh/profiles/dev");
        let bundle = profile.join("node_modules/sample");
        fs::create_dir_all(&codex).unwrap();
        fs::create_dir_all(&bundle).unwrap();
        let manifest = codex.join("plugin.json");
        let doc = r#"{"name":"sample","$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json","mcpServers":"./mcp.json"}"#;
        fs::write(&manifest, doc).unwrap();
        fs::write(codex.join("mcp.json"),serde_json::json!({"mcpServers":{"fixture":{"type":"http","url":"https://example.invalid","headers":{"Authorization":SECRET}}}}).to_string()).unwrap();
        let index = profile.join("package.json");
        fs::write(&index, r#"{"dsh":{"profile":{"bundles":["sample"]}}}"#).unwrap();
        fs::write(
            bundle.join("package.json"),
            r#"{"name":"sample","dsh":{"bundle":{"patch":"./patch.yml"}}}"#,
        )
        .unwrap();
        fs::write(bundle.join("patch.yml"),format!("- id: row\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: fixture\n    transport: stdio\n    command: NEVER_LAUNCH\n    env:\n      SECRET: {SECRET}\n")).unwrap();
        let mut db = crate::storage::open(&home.join("index.db")).unwrap();
        resources::initialize(&mut db, home.into(), None).unwrap();
        let plugins = ids(&db, "Plugin");
        let mcp = ids(&db, "Mcp");
        for pair in [&plugins, &mcp] {
            let bytes = serde_json::to_vec(&compare(&db, &pair[0], &pair[1]).unwrap()).unwrap();
            check_safe(&bytes);
            assert!(std::str::from_utf8(&bytes).unwrap().contains("REDACTED"));
        }
        fs::write(&manifest, format!("{doc} ")).unwrap();
        assert!(matches!(
            compare(&db, &plugins[0], &plugins[1]),
            Err(CompareError::Changed { .. })
        ));
        fs::write(&manifest, doc).unwrap();
        fs::write(index, r#"{"dsh":{"profile":{"bundles":[]}}}"#).unwrap();
        for pair in [&plugins, &mcp] {
            assert!(matches!(
                compare(&db, &pair[0], &pair[1]),
                Err(CompareError::Source {
                    kind: IndexError::NotFound,
                    ..
                })
            ));
        }
    }

    #[test]
    fn native_compare_undeclared_package_files_and_escape() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let cache = home.join(".codex/plugins/cache/local/sample");
        let a = cache.join("1");
        let b = cache.join("2");
        for dir in [&a, &b] {
            fs::create_dir_all(dir.join("hooks")).unwrap();
            fs::write(dir.join("plugin.json"),r#"{"name":"sample","$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"}"#).unwrap();
            fs::write(dir.join("hooks/fixture.js"), SECRET).unwrap();
        }
        let dbfile = home.join("index.db");
        let mut db = crate::storage::open(&dbfile).unwrap();
        resources::initialize(&mut db, home.into(), None).unwrap();
        let pair = ids(&db, "Plugin");
        let count = db.total_changes();
        let run = || compare(&db, &pair[0], &pair[1]);
        let check = |expected: Option<&str>| {
            let value = serde_json::to_value(run().unwrap()).unwrap();
            let bytes = serde_json::to_vec(&value).unwrap();
            check_safe(&bytes);
            if let Some(name) = expected {
                assert!(value["changes"].to_string().contains(name));
            } else {
                assert!(value["changes"].as_array().unwrap().is_empty());
            }
        };
        check(None);
        fs::write(b.join("hooks/fixture.js"), "NATIVE_SECOND_SECRET").unwrap();
        check(Some("fixture.js"));
        fs::write(b.join("hooks/fixture.js"), SECRET).unwrap();
        check(None);
        fs::write(a.join("extra.bin"), [0, 255, 1]).unwrap();
        check(Some("extra.bin"));
        fs::write(b.join("extra.bin"), [0, 255, 1]).unwrap();
        check(None);
        fs::remove_file(a.join("extra.bin")).unwrap();
        check(Some("extra.bin"));
        #[cfg(windows)]
        junction::create(home, a.join("escape")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(home, a.join("escape")).unwrap();
        assert!(matches!(
            run(),
            Err(CompareError::Source {
                kind: IndexError::InvalidRoot,
                ..
            })
        ));
        assert_eq!(count, db.total_changes());
        drop(db);
        check_safe(&fs::read(dbfile).unwrap());
    }

    #[test]
    fn native_compare_same_transport_masks_each_changed_field() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let config = home.join(".claude.json");
        fs::create_dir_all(home.join(".claude/skills")).unwrap();
        let dbfile = home.join("index.db");
        for field in [
            "command",
            "url",
            "env",
            "headers",
            "authorization",
            "token",
            "args",
            "unknown-secret-field",
        ] {
            let make = |secret: &str| {
                let mut row = if field == "command" {
                    serde_json::json!({"type":"stdio"})
                } else {
                    serde_json::json!({"type":"http"})
                };
                row[field] = match field {
                    "env" | "headers" => serde_json::json!({"Authorization":secret}),
                    "args" => serde_json::json!([secret]),
                    _ => serde_json::json!(secret),
                };
                row
            };
            let write = |second: &str| {
                fs::write(
                    &config,
                    serde_json::json!({"mcpServers":{"first":make(SECRET),"second":make(second)}})
                        .to_string(),
                )
                .unwrap()
            };
            write(SECRET);
            let mut db = crate::storage::open(&dbfile).unwrap();
            let agents = resources::initialize(&mut db, home.into(), None).unwrap();
            resources::refresh(&mut db, &agents).unwrap();
            let pair = ids(&db, "Mcp");
            let count = db.total_changes();
            let run = || serde_json::to_value(compare(&db, &pair[0], &pair[1]).unwrap()).unwrap();
            let same = run();
            assert!(same["changes"].as_array().unwrap().is_empty());
            write("NATIVE_SECOND_SECRET");
            let diff = run();
            assert!(same["left"] == diff["left"] && same["right"] == diff["right"]);
            let changes = diff["changes"].to_string();
            assert!(
                changes.contains("REDACTED")
                    && changes.contains(if field == "unknown-secret-field" {
                        "other"
                    } else {
                        field
                    })
            );
            assert!(!changes.contains("unknown-secret-field"));
            check_safe(&serde_json::to_vec(&diff).unwrap());
            write(SECRET);
            assert!(run() == same);
            assert_eq!(count, db.total_changes());
        }
        check_safe(&fs::read(dbfile).unwrap());
    }

    #[test]
    fn native_compare_same_transport_toml_and_yaml() {
        for harness in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let home = tmp.path();
            let config = home.join(if harness {
                ".dsh/cordis.patch.yml"
            } else {
                ".codex/config.toml"
            });
            fs::create_dir_all(config.parent().unwrap()).unwrap();
            let write = |second: &str| {
                let mut text = String::new();
                for (id, secret) in [("a", SECRET), ("b", second)] {
                    if harness {
                        text.push_str(&format!("- id: {id}\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: fixture\n    transport: stdio\n    command: NEVER_LAUNCH\n    env:\n      SECRET: {secret}\n"));
                    } else {
                        text.push_str(&format!("[mcp_servers.{id}]\ncommand='NEVER_LAUNCH'\nenv={{SECRET='{secret}'}}\n"));
                    }
                }
                fs::write(&config, text).unwrap();
            };
            write(SECRET);
            let path = home.join("index.db");
            let mut db = crate::storage::open(&path).unwrap();
            resources::initialize(&mut db, home.into(), None).unwrap();
            let ids = ids(&db, "Mcp");
            let count = db.total_changes();
            let run = || serde_json::to_value(compare(&db, &ids[0], &ids[1]).unwrap()).unwrap();
            let before = run();
            assert!(before["changes"].as_array().unwrap().is_empty());
            write("NATIVE_SECOND_SECRET");
            let after = run();
            assert!(after["changes"].to_string().contains("env"));
            assert!(before["left"] == after["left"] && before["right"] == after["right"]);
            check_safe(&serde_json::to_vec(&after).unwrap());
            assert_eq!(count, db.total_changes());
            drop(db);
            check_safe(&fs::read(path).unwrap());
        }
    }
}
