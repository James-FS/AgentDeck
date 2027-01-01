use super::*;
use crate::agents::workbuddy::{AI, CN};
use serde_json::json;
use std::io::Write;

fn event(id: &str, kind: &str) -> serde_json::Value {
    json!({"type":kind,"role":"assistant","sessionId":"session-1","timestamp":123456,"cwd":"registered",
        "content":"PRIVATE_BODY","providerData":{"messageId":id,"model":"glm-test","conversationRequestId":"SHARED_TURN",
        "usage":{"inputTokens":100,"outputTokens":25,"totalTokens":125,
            "inputTokensDetails":[{"cached_tokens":40}],"outputTokensDetails":[{"reasoning_tokens":8}]},
        "rawUsage":{"prompt_tokens":100,"completion_tokens":25,"prompt_cache_write_tokens":10}}})
}
fn grouped(db: &Connection, id: Option<&str>, dimension: UsageDimension) -> Vec<UsageGroup> {
    groups(
        db,
        UsageQuery {
            instance_id: id.map(String::from),
            dimension,
            ..query::whole_session()
        },
        None,
        None,
    )
    .unwrap()
}

#[test]
fn both_editions_mirrors_subagents_partial_tail_and_clear() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let index = home.join("index.db");
    let mut db = crate::storage::open(&index).unwrap();
    db.execute("INSERT INTO registered_projects VALUES('registered')", [])
        .unwrap();
    let [(_, cn), (_, ai)] = workbuddy::roots(home);
    let dir = cn.join("projects/a");
    let nested = dir.join("session-1/subagents");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(ai.join("projects/b")).unwrap();
    let log = dir.join("session-1.jsonl");
    let call = event("PRIVATE_CALL", "function_call");
    let mut mirror = event("PRIVATE_CALL", "message");
    mirror["providerData"]["rawUsage"]["request_id"] = json!("different-id");
    let mut fork = event("fork", "message");
    fork["sessionId"] = json!("copied");
    fork["forkedFrom"] = json!({"sessionId":"session-1"});
    let mut bad = event("bad", "message");
    bad["providerData"]["usage"]["totalTokens"] = json!(500);
    let end = event("next", "message").to_string();
    fs::write(
        &log,
        format!(
            "{call}\n{mirror}\n{fork}\n{bad}\n{{\"type\":\"summary\"}}\n{}",
            &end[..20]
        ),
    )
    .unwrap();
    let mut sub = event("child", "function_call");
    sub["sessionId"] = json!("child");
    fs::write(nested.join("agent-01.jsonl"), format!("{sub}\n")).unwrap();
    fs::write(ai.join("projects/b/chat.jsonl"), format!("{call}\n")).unwrap();
    let before = fs::read(&log).unwrap();
    let report = refresh_home(&mut db, home, false, None).unwrap();
    assert_eq!(
        (report.scanned_files, report.inserted, report.skipped_lines),
        (3, 3, 1)
    );
    assert_eq!(fs::read(&log).unwrap(), before);
    let both = grouped(&db, None, UsageDimension::Agent);
    assert_eq!(both.len(), 1);
    let row = &both[0];
    assert_eq!(row.bucket.as_deref(), Some("workbuddy"));
    assert_eq!(
        (
            row.input_uncached,
            row.cache_read,
            row.cache_write,
            row.cache_input
        ),
        (Some(150), Some(120), Some(30), Some(300))
    );
    assert_eq!(
        (row.output_total, row.reasoning, row.unavailable),
        (Some(75), Some(24), 3)
    );
    assert_eq!(row.project_id.as_deref(), Some("registered"));
    assert_eq!(row.models, ["glm-test"]);
    for (id, n) in [(CN, 2), (AI, 1), ("workbuddy", 3)] {
        let rows = grouped(&db, Some(id), UsageDimension::Session);
        assert_eq!(rows.len(), n);
    }
    writeln!(
        fs::OpenOptions::new().append(true).open(&log).unwrap(),
        "{}",
        &end[20..]
    )
    .unwrap();
    let paths = BTreeSet::from([log]);
    let append = refresh_home(&mut db, home, false, Some(&paths)).unwrap();
    assert_eq!((append.scanned_files, append.inserted), (1, 1));
    drop(db);
    let mut db = crate::storage::open(&index).unwrap();
    assert_eq!(
        refresh_home(&mut db, home, false, None).unwrap().inserted,
        0
    );
    assert_eq!(refresh_home(&mut db, home, true, None).unwrap().inserted, 0);
    assert_eq!(
        clear(
            &mut db,
            ClearScope {
                source_key: Some(CN.into()),
                session_id: Some("session-1".into()),
                start_ms: 123456,
                end_ms: 123457
            }
        )
        .unwrap(),
        2
    );
    assert_eq!(refresh_home(&mut db, home, true, None).unwrap().inserted, 0);
    assert_eq!(grouped(&db, None, UsageDimension::Agent)[0].requests, 2);
    drop(db);
    let stored = fs::read(index).unwrap();
    for secret in ["PRIVATE_BODY", "PRIVATE_CALL", "SHARED_TURN"] {
        assert!(!stored.windows(secret.len()).any(|b| b == secret.as_bytes()))
    }
}

#[test]
fn provider_and_normalized_counts_are_not_additive() {
    let raw = json!({"prompt_tokens":50,"completion_tokens":12,"total_tokens":62,"prompt_cache_hit_tokens":20,"prompt_cache_write_tokens":2,"completion_thinking_tokens":3});
    let mut row = json!({"timestamp":12345,"sessionId":"session","type":"function_call","providerData":{"rawUsage":raw,"messageId":"request","requestModelId":"test"}});
    let parse = |v: &serde_json::Value| workbuddy::parse(v.to_string().as_bytes());
    let t = parse(&row).unwrap().unwrap().delta.unwrap();
    assert_eq!(
        (
            t.input_uncached,
            t.output_total,
            t.cache_read,
            t.cache_write,
            t.reasoning
        ),
        (Some(28), Some(12), Some(20), Some(2), Some(3))
    );
    row["message"] = json!({"usage":{"input_tokens":50,"output_tokens":12,"total_tokens":62,"cache_read_input_tokens":20}});
    assert!(parse(&row).unwrap().unwrap().delta == Some(t));
    row["providerData"]["rawUsage"] = json!(null);
    let t = parse(&row).unwrap().unwrap().delta.unwrap();
    assert_eq!(
        (t.input_uncached, t.cache_write, t.reasoning),
        (Some(30), None, None)
    );
    row["message"]["usage"]["cache_read_input_tokens"] = json!(51);
    assert!(matches!(parse(&row), Err(UsageError::InvalidRecord)));
    row["role"] = json!("user");
    assert!(parse(&row).unwrap().is_none());
}

#[test]
fn wal_credits_deduplicate_and_do_not_use_context_or_write_source() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let index = home.join("index.db");
    let mut db = crate::storage::open(&index).unwrap();
    let root = home.join(".workbuddy");
    fs::create_dir(&root).unwrap();
    let path = root.join("workbuddy.db");
    let ledger = Connection::open(&path).unwrap();
    ledger
        .execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;
        CREATE TABLE session_usage(used INTEGER,size INTEGER, credit_json TEXT);
        INSERT INTO session_usage VALUES(1234,6000,NULL);",
        )
        .unwrap();
    let dirty = BTreeSet::from([path.clone()]);
    let refresh = |db: &mut Connection| refresh_home(db, home, false, Some(&dirty)).unwrap();
    assert_eq!(refresh(&mut db).quota_updates, 0);
    assert!(quota::get(&db, CN, None).unwrap().snapshot.is_none());
    ledger
        .execute(
            "INSERT INTO session_usage VALUES(9,90,?)",
            [r#"{"PRIVATE_BILL":0.25,"key2":0}"#],
        )
        .unwrap();
    ledger
        .execute(
            "INSERT INTO session_usage VALUES(9,90,?)",
            [r#"{"PRIVATE_BILL":0.25,"key3":1}"#],
        )
        .unwrap();
    let wal = path.with_extension("db-wal");
    let before = fs::read(&wal).unwrap();
    assert_eq!(refresh(&mut db).quota_updates, 1);
    assert_eq!(fs::read(&wal).unwrap(), before);
    assert_eq!(refresh(&mut db).quota_updates, 0);
    let state = quota::get(&db, CN, None).unwrap();
    assert!(!state.authorized);
    let snap = state.snapshot.unwrap();
    assert_eq!(snap.windows[0].spent_credits, Some(1.25));
    assert_eq!(snap.windows[0].used_ratio, None);
    assert!(matches!(
        quota::registered(&db, CN),
        Err(quota::QuotaError::InvalidInstance)
    ));
    let summary = serde_json::to_value(crate::desktop::summary::quotas(&db).unwrap()).unwrap();
    assert_eq!(
        summary[0]["state"]["snapshot"]["windows"][0]["spent_credits"],
        1.25
    );
    assert!(grouped(&db, None, UsageDimension::Agent).is_empty());
    ledger
        .execute("INSERT INTO session_usage VALUES(1,1,'not-json')", [])
        .unwrap();
    let failed = refresh(&mut db);
    assert_eq!((failed.unreadable_sessions, failed.quota_updates), (1, 1));
    let stale = quota::get(&db, CN, None).unwrap();
    assert!(matches!(stale.status, quota::QuotaStatus::Expired));
    assert_eq!(stale.snapshot.unwrap().fetched_at_ms, snap.fetched_at_ms);
    ledger
        .execute("DELETE FROM session_usage WHERE credit_json='not-json'", [])
        .unwrap();
    assert_eq!(refresh(&mut db).quota_updates, 1);
    assert!(matches!(
        quota::get(&db, CN, None).unwrap().status,
        quota::QuotaStatus::Available
    ));
    ledger
        .execute_batch("BEGIN IMMEDIATE; DELETE FROM session_usage;")
        .unwrap();
    assert_eq!(refresh(&mut db).quota_updates, 0);
    ledger.execute_batch("COMMIT").unwrap();
    assert_eq!(refresh(&mut db).quota_updates, 1);
    assert!(quota::get(&db, CN, None).unwrap().snapshot.is_none());
    drop(db);
    assert!(
        !fs::read(index)
            .unwrap()
            .windows(12)
            .any(|s| s == b"PRIVATE_BILL")
    );
}
