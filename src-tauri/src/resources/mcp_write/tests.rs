use super::*;
use crate::resources::{
    self,
    write::{self, Change},
};
use std::fs;
const TOML: &str = "\u{feff}# keep\r\n[mcp_servers.first]\r\ncommand = \"NEVER_RUN\" # keep\r\nargs = [\"${ENV_VAR}\"]\r\n[mcp_servers.other]\r\nurl = \"https://example.invalid\"\r\nhttp_headers = { Authorization = \"PRIVATE_SAMPLE_X\" }\r\n";
const JSON: &str = r#"{"mcpServers":{"first":{"command":"NEVER_RUN","env":{"KEY":"${ENV_VAR}"}},"other":{"type":"sse","url":"https://example.invalid"}}}"#;
const YAML: &str = "- id: one\n  name: '@deepseek-ai/dsh-mcp-client'\n  config:\n    serverName: first\n    transport: stdio\n    command: \"NEVER_RUN\" # keep\n    args: [\"${ENV_VAR}\"]\n";
#[test]
fn static_checks() {
    for (fmt, text) in [
        (Json, JSON),
        (Yaml, YAML),
        (Toml, TOML),
        (
            Yaml,
            "- id: x\n  name: '@deepseek-ai/dsh-mcp-client'\n  config: {serverName: x, transport: streamable-http, url: 'http://localhost:1'}",
        ),
    ] {
        assert!(validate(fmt, text).is_empty());
    }
    for (fmt, text) in [
        (Json, "["),
        (Toml, "[bad"),
        (
            Toml,
            "[mcp_servers.x]\ncommand='never'\n[[skills.config]]\npath='relative'\nenabled=true",
        ),
        (Yaml, "["),
        (Json, r#"{"mcpServers":{"":{"command":"x"}}}"#),
        (Json, r#"{"mcpServers":{"x":4}}"#),
        (Json, r#"{"mcpServers":{"x":{"args":[1],"command":"x"}}}"#),
        (
            Json,
            r#"{"mcpServers":{"x":{"command":"x","env":{"PRIVATE_SAMPLE_X":5}}}}"#,
        ),
        (Toml, "[mcp_servers.x]\nurl='file://PRIVATE_SAMPLE_X'"),
        (
            Json,
            r#"{"mcpServers":{"x":{"type":"sse","url":"javascript:PRIVATE_SAMPLE_X"}}}"#,
        ),
        (
            Yaml,
            "- id: x\n  name: '@deepseek-ai/dsh-mcp-client'\n  config: {serverName: x, transport: stdio}",
        ),
    ] {
        let issues = validate(fmt, text);
        assert!(!issues.is_empty());
        let response = serde_json::to_string(&issues).unwrap();
        assert!(
            !response.contains("PRIVATE_SAMPLE_X")
                && !response.contains(&resources::digest(b"PRIVATE_SAMPLE_X"))
        );
    }
}
fn id(db: &rusqlite::Connection) -> String {
    db.query_row("SELECT id FROM local_entries WHERE json_extract(data,'$.definition.Mcp.key') IN ('first','one/first')",[],|r|r.get(0)).unwrap()
}
#[test]
fn save_and_restore() {
    for (name, text) in [
        (".codex/config.toml", TOML),
        (".claude.json", JSON),
        (".dsh/cordis.patch.yml", YAML),
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join(name);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::create_dir_all(tmp.path().join(".claude/skills")).unwrap();
        fs::write(&p, text).unwrap();
        let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
        resources::initialize(&mut db, tmp.path().into(), None).unwrap();
        let binding = id(&db);
        let token = write::meta(&db, &binding).unwrap().token;
        assert!(
            token != resources::digest(text.as_bytes())
                && token != resources::digest(b"PRIVATE_SAMPLE_X")
        );
        let stamp = p.metadata().unwrap().modified().unwrap();
        for edit in [Edit::Raw("[".into()), Edit::Command("".into())] {
            assert!(matches!(
                write::apply(&mut db, &binding, &token, Change::Mcp(&edit)),
                Err(Error::InvalidConfig)
            ));
            assert_eq!(p.metadata().unwrap().modified().unwrap(), stamp);
            assert!(fs::read_to_string(&p).unwrap() == text);
        }
        let edit = Edit::Command("SECOND_SECRET_Y".into());
        fs::write(&p, text.replace("NEVER_RUN", "external")).unwrap();
        let err = write::apply(&mut db, &binding, &token, Change::Mcp(&edit)).unwrap_err();
        assert!(matches!(err, Error::Conflict(_)));
        assert!(!serde_json::to_string(&err).unwrap().contains("external"));
        fs::write(&p, text).unwrap();
        let op = write::apply(&mut db, &binding, &token, Change::Mcp(&edit)).unwrap();
        let updated = text.replace("NEVER_RUN", "SECOND_SECRET_Y");
        assert!(fs::read_to_string(&p).unwrap() == updated);
        let preview = serde_json::to_value(write::preview(&db, &op).unwrap()).unwrap();
        assert_eq!(preview["external_change"], false);
        assert!(preview["current_version"].is_null());
        let fresh = id(&db);
        let current = write::meta(&db, &fresh).unwrap().token;
        assert_ne!(token, current);
        assert_eq!(current, write::config_token(&db, &op).unwrap());
        let raw = Edit::Raw(text.replace("NEVER_RUN", "raw"));
        write::apply(&mut db, &fresh, &current, Change::Mcp(&raw)).unwrap();
        let force = write::config_token(&db, &op).unwrap();
        assert!(matches!(
            write::apply(&mut db, &op, &current, Change::Restore(true)),
            Err(Error::Conflict(_))
        ));
        assert!(matches!(
            write::apply(&mut db, &op, &force, Change::Restore(false)),
            Err(Error::ExternalConflict(_))
        ));
        let undo = write::apply(&mut db, &op, &force, Change::Restore(true)).unwrap();
        assert!(fs::read_to_string(&p).unwrap() == text);
        assert!(
            fs::read_to_string(tmp.path().join("backups").join(undo)).unwrap()
                == text.replace("NEVER_RUN", "raw")
        );
        let leaked:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM operations WHERE instr(id||target||locator||file_key||action||before_version||after_version,?1)>0 OR instr(id||target||locator||file_key||action||before_version||after_version,?2)>0)",["PRIVATE_SAMPLE_X","SECOND_SECRET_Y"],|r|r.get(0)).unwrap();
        assert!(!leaked);
    }
}

#[test]
fn blocked_backup_and_owner() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join(".codex/config.toml");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, TOML).unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    resources::initialize(&mut db, tmp.path().into(), None).unwrap();
    let binding = id(&db);
    let token = write::meta(&db, &binding).unwrap().token;
    let dir = tmp.path().join("backups");
    assert_eq!(dir.join("version.key").metadata().unwrap().len(), 32);
    fs::rename(&dir, tmp.path().join("locked")).unwrap();
    fs::write(&dir, "blocked").unwrap();
    let stamp = p.metadata().unwrap().modified().unwrap();
    assert!(matches!(
        write::apply(
            &mut db,
            &binding,
            &token,
            Change::Mcp(&Edit::Command("never".into()))
        ),
        Err(Error::BackupFailed)
    ));
    assert_eq!(stamp, p.metadata().unwrap().modified().unwrap());
    assert!(fs::read_to_string(&p).unwrap() == TOML);
    db.execute(
        "UPDATE local_entries SET data=json_set(data,'$.origin','Plugin')",
        [],
    )
    .unwrap();
    assert!(matches!(
        write::meta(&db, &binding),
        Err(Error::UnsupportedOperation)
    ));
}
#[test]
fn rfc4231_case_one() {
    let mut key = [0; 32];
    key[..20].fill(0x0b);
    assert_eq!(
        crate::backup::version_token(&key, b"Hi There"),
        "v1:b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
    );
}

#[test]
fn missing_key_is_not_replaced() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join(".codex/config.toml");
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, TOML).unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    resources::initialize(&mut db, tmp.path().into(), None).unwrap();
    let binding = id(&db);
    let token = write::meta(&db, &binding).unwrap().token;
    let op = write::apply(
        &mut db,
        &binding,
        &token,
        Change::Mcp(&Edit::Command("never".into())),
    )
    .unwrap();
    let key = tmp.path().join("backups/version.key");
    fs::rename(&key, tmp.path().join("saved-key")).unwrap();
    assert!(matches!(write::preview(&db, &op), Err(Error::BackupFailed)));
    assert!(matches!(
        write::meta(&db, &id(&db)),
        Err(Error::BackupFailed)
    ));
    assert!(!key.exists());
}
