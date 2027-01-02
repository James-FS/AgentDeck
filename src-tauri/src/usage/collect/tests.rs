use super::*;
use resources::{Agent, Client, Discovery, digest};
use serde_json::json;
fn add(db: &Connection, base: &Path, client: Client) -> std::path::PathBuf {
    let id = client.name();
    let root = base.join(id);
    let path = root
        .join(adapter::directory(client))
        .join("sub/rollout-test.jsonl");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let agent = Agent {
        id: id.into(),
        client,
        name: id.into(),
        root: root.to_str().unwrap().into(),
        discovery: Discovery::Manual,
        capabilities: vec![],
    };
    db.execute(
        "INSERT INTO agents VALUES(?,?)",
        params![id, serde_json::to_string(&agent).unwrap()],
    )
    .unwrap();
    path
}
fn state(p: &Path) -> (String, u64, std::time::SystemTime) {
    let m = p.metadata().unwrap();
    (
        digest(&fs::read(p).unwrap()),
        m.len(),
        m.modified().unwrap(),
    )
}
fn claude(n: u32) -> String {
    format!(
        "{}\n",
        json!({"type":"assistant","sessionId":"s","requestId":"req","attempt":n,"timestamp":n,"cwd":"known","message":{"model":"m","content":"CONVERSATION_BODY_SENTINEL","usage":{"input_tokens":2,"output_tokens":4,"cache_read_input_tokens":3,"cache_creation_input_tokens":5}}})
    )
}
fn summary(db: &Connection) -> Vec<UsageGroup> {
    groups(
        db,
        UsageQuery {
            start_ms: 0,
            end_ms: 20000,
            source_key: None,
            instance_id: None,
            client_family: None,
            client_instance: None,
            model: None,
            order_by_tokens: None,
            weekday_hour: None,
            project_id: None,
            account_id: None,
            dimension: UsageDimension::Agent,
            utc_offset_minutes: 0,
        },
        None,
        None,
    )
    .unwrap()
}
#[test]
fn three_clients_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("skills.db");
    let mut db = crate::storage::open(&path).unwrap();
    db.execute("INSERT INTO registered_projects VALUES('known')", [])
        .unwrap();
    let c = add(&db, tmp.path(), Client::Codex);
    let a = add(&db, tmp.path(), Client::ClaudeCode);
    let h = add(&db, tmp.path(), Client::DeepSeekHarness);
    let mut data=json!({"type":"token_usage_record","timestamp":"1970-01-01T00:00:01.000Z","thread_id":"t","response_id":"r","request_started_at":100,"request_first_token_at":200,"request_ended_at":1200,"usage":{"input_tokens":8,"cached_input_tokens":3,"output_tokens":10,"reasoning_tokens":4}}).to_string();
    for (id, n, r) in [("r", 10, 4), ("next", 15, 5), ("reset", 2, 1)] {
        data.push('\n');
        data.push_str(&json!({"type":"token_count","thread_id":"t","timestamp":2000,"response_id":id,"info":{"last_token_usage":{"output_tokens":99},"total_token_usage":{"output_tokens":n,"reasoning_tokens":r}}}).to_string());
    }
    fs::write(&c, format!("{data}\n")).unwrap();
    fs::write(&a, claude(1) + &claude(1) + &claude(2)).unwrap();
    let row = json!({"type":"response","session_id":"d","response_id":"ds","seq":1,"timestamp":3,"task_started_at":0,"task_ended_at":100,"tool":"TOOL_OUTPUT_SENTINEL","env":"API_KEY_SENTINEL","usage":{"prompt_tokens":17,"prompt_cache_hit_tokens":6,"prompt_cache_miss_tokens":11,"completion_tokens":7,"reasoning_tokens":2}});
    fs::write(&h, format!("{row}\n{row}\n{{}}\n")).unwrap();
    let bin = h.with_file_name("binary.jsonl");
    fs::write(&bin, [0x28, 0xb5, 0x2f, 0xfd]).unwrap();
    let alias = a.with_file_name("alias.jsonl");
    fs::hard_link(&a, &alias).unwrap();
    let files = [c, a, h, bin, alias];
    let before = files.each_ref().map(|p| state(p));
    let report = refresh(&mut db, false).unwrap();
    assert_eq!(
        (
            report.scanned_files,
            report.unsupported_files,
            report.inserted,
            report.skipped_lines
        ),
        (3, 1, 6, 1)
    );
    let rows = summary(&db);
    assert_eq!(rows.len(), 3);
    let [a, c, h] = rows.as_slice() else {
        unreachable!()
    };
    assert_eq!(
        (
            a.input_uncached,
            a.cache_read,
            a.cache_write,
            a.output_total
        ),
        (Some(4), Some(6), Some(10), Some(8))
    );
    assert_eq!(a.project_id.as_deref(), Some("known"));
    assert_eq!(
        (c.output_total, c.reasoning, c.measured_tps, c.avg_ttft_ms),
        (Some(17), Some(6), Some(10.), Some(100.))
    );
    assert_eq!(
        (
            h.input_uncached,
            h.cache_read,
            h.output_total,
            h.reasoning,
            h.unavailable
        ),
        (Some(11), Some(6), Some(7), Some(2), 1)
    );
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    assert_eq!(before, files.each_ref().map(|p| state(p)));
    let ipc = serde_json::to_string(&(report, rows)).unwrap();
    drop(db);
    let bytes = fs::read(path).unwrap();
    for s in [
        "CONVERSATION_BODY_SENTINEL",
        "TOOL_OUTPUT_SENTINEL",
        "API_KEY_SENTINEL",
    ] {
        for needle in [s, &digest(s.as_bytes())] {
            assert!(
                !bytes.windows(needle.len()).any(|b| b == needle.as_bytes())
                    && !ipc.contains(needle)
            );
        }
    }
}
#[test]
fn incremental_rescan_and_clear() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let p = add(&db, tmp.path(), Client::ClaudeCode);
    let mut scan = |data: String, expected| {
        fs::write(&p, data).unwrap();
        let before = state(&p);
        assert_eq!(refresh(&mut db, false).unwrap().inserted, expected);
        assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
        assert_eq!(state(&p), before);
    };
    scan(claude(1) + claude(2).trim_end(), 1);
    scan(claude(1) + &claude(2), 1);
    fs::rename(&p, p.with_file_name("old.jsonl")).unwrap();
    scan(claude(2) + &claude(3), 1);
    scan(claude(4), 1);
    scan(claude(5), 1);
    assert_eq!(summary(&db)[0].requests, 5);
    clear(
        &mut db,
        ClearScope {
            start_ms: 1,
            end_ms: 3,
            source_key: None,
            session_id: None,
        },
    )
    .unwrap();
    fs::write(&p, claude(1) + &claude(2) + &claude(6)).unwrap();
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 1);
    assert_eq!(summary(&db)[0].requests, 4);
}

#[test]
fn codex_rollout_header_survives_resume_without_cross_file_attribution() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("skills.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    let path = add(&db, tmp.path(), Client::Codex);
    let event = |n| {
        json!({
            "timestamp": n, "type": "event_msg", "payload": {
                "type": "token_count",
                "info": {"total_token_usage": {"input_tokens": 15, "cached_input_tokens": 3, "output_tokens": n}}
            }
        })
    };
    let meta = json!({"type":"session_meta","payload":{"id":"rollout-1","instructions":"BODY_NOT_FOR_DB"}});
    fs::write(&path, format!("{meta}\n{}\n", event(9))).unwrap();
    fs::write(
        path.with_file_name("orphan.jsonl"),
        format!("{}\n", event(99)),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    let mut log = fs::OpenOptions::new().append(true).open(&path).unwrap();
    write!(log, "{}", event(14)).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 0);
    writeln!(log).unwrap();
    drop(log);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let rows = summary(&db);
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(
        (r.requests, r.input_uncached, r.cache_read, r.output_total),
        (2, Some(12), Some(3), Some(14))
    );
    let session: String = db
        .query_row("SELECT session_id FROM usage_sessions", [], |r| r.get(0))
        .unwrap();
    assert_eq!(session, "rollout-1");
    drop(db);
    assert!(
        !fs::read(db_path)
            .unwrap()
            .windows(b"BODY_NOT_FOR_DB".len())
            .any(|w| w == b"BODY_NOT_FOR_DB")
    );
}

#[test]
fn corrupt_cache_counts_and_duplicate_snapshots_do_not_inflate_usage() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let c = add(&db, tmp.path(), Client::Codex);
    let mut text = String::new();
    for (id, read, n) in [("bad", 9, 1), ("one", 2, 4), ("echo", 2, 4), ("next", 2, 8)] {
        text.push_str(&json!({"type":"token_count","thread_id":"t","timestamp":2000,"response_id":id,"info":{"total_token_usage":{"input_tokens":8,"cached_input_tokens":read,"output_tokens":n}}}).to_string());
        text.push('\n');
    }
    fs::write(c, text).unwrap();
    let report = refresh(&mut db, false).unwrap();
    assert_eq!((report.inserted, report.skipped_lines), (2, 1));
    assert_eq!(summary(&db)[0].output_total, Some(8));
}

#[test]
fn harness_partial_cache_split_preserves_prompt_total() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let p = add(&db, tmp.path(), Client::DeepSeekHarness);
    let mut text = String::new();
    for (i, usage) in [
        json!({"prompt_tokens":10,"prompt_cache_hit_tokens":6}),
        json!({"prompt_tokens":9,"prompt_cache_miss_tokens":7}),
        json!({"prompt_tokens":3,"prompt_cache_miss_tokens":5}),
    ]
    .into_iter()
    .enumerate()
    {
        text.push_str(&json!({"type":"response","session_id":"s","response_id":format!("id{i}"),"timestamp":10,"usage":usage}).to_string());
        text.push('\n');
    }
    fs::write(p, text).unwrap();
    let report = refresh(&mut db, false).unwrap();
    assert_eq!((report.inserted, report.skipped_lines), (2, 1));
    let rows = summary(&db);
    assert_eq!(
        (rows[0].input_uncached, rows[0].cache_read),
        (Some(11), Some(8))
    );
}

#[test]
fn distinct_turn_snapshots_replay_with_a_legacy_turn_record() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let p = add(&db, tmp.path(), Client::Codex);
    let line = |at, n| {
        format!(
            "{}\n",
            json!({
                "type":"event_msg","timestamp":at,
                "payload":{"type":"token_count","thread_id":"thread","turn_id":"turn",
                    "info":{"total_token_usage":{"output_tokens":n}}}
            })
        )
    };
    fs::write(&p, line(1000, 10)).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    db.execute(
        "UPDATE usage_records SET record_key=?",
        [json!(["thread", "turn"]).to_string()],
    )
    .unwrap();
    fs::write(
        &p,
        line(1000, 10) + &line(2000, 15) + &line(2000, 19) + &line(3000, 19),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 2);
    assert_eq!(summary(&db)[0].output_total, Some(19));
    assert_eq!(summary(&db)[0].requests, 3);
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
}

#[test]
fn shared_physical_source_is_skipped_when_client_formats_disagree() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let claude_path = add(&db, tmp.path(), Client::ClaudeCode);
    let codex_alias = add(&db, tmp.path(), Client::Codex);
    fs::write(&claude_path, claude(1)).unwrap();
    fs::hard_link(&claude_path, &codex_alias).unwrap();
    let ambiguous = refresh(&mut db, false).unwrap();
    assert_eq!((ambiguous.ambiguous_files, ambiguous.scanned_files), (1, 0));
    assert!(summary(&db).is_empty());

    fs::remove_file(&codex_alias).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    fs::hard_link(&claude_path, &codex_alias).unwrap();
    use std::io::Write;
    File::options()
        .append(true)
        .open(&codex_alias)
        .unwrap()
        .write_all(claude(2).as_bytes())
        .unwrap();
    assert_eq!(refresh(&mut db, true).unwrap().ambiguous_files, 1);
    assert_eq!(summary(&db)[0].requests, 1);
    let held = claude_path.with_extension("held");
    fs::rename(&claude_path, &held).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().ambiguous_files, 1);
    fs::rename(&held, &claude_path).unwrap();
    fs::remove_file(&codex_alias).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    assert_eq!(summary(&db)[0].requests, 2);
}

#[test]
fn codex_quota_accepts_complete_local_windows_without_authorization() {
    use crate::quota::{self, QuotaSource, QuotaStatus};
    let tmp = tempfile::tempdir().unwrap();
    let index = tmp.path().join("skills.db");
    let mut db = crate::storage::open(&index).unwrap();
    let p = add(&db, tmp.path(), Client::Codex);
    let event = |at, id, percentage| {
        format!(
            "{}\n",
            json!({
                "type":"event_msg", "timestamp":at, "ignored":"PRIVATE_TOOL_SENTINEL",
                "payload":{"type":"token_count","info":null,"rate_limits":{
                    "limit_id":id,
                    "primary":{"used_percent":percentage,"window_minutes":300,"resets_at":2000},
                    "secondary":{"used_percent":0,"window_minutes":10080,"resets_at":3000},
                    "credits":{"balance":"PRIVATE_QUOTA_SENTINEL"}
                }}
            })
        )
    };
    let good = event(1_000_000, "codex", 10.5);
    let different_bucket = event(1_100_000, "model-specific", 11.0);
    let invalid = event(1_200_000, "codex", 105.0);
    let latest = event(1_300_000, "codex", 25.0);
    fs::write(
        &p,
        good.clone() + &different_bucket + &invalid + latest.trim_end(),
    )
    .unwrap();
    let report = refresh(&mut db, false).unwrap();
    assert_eq!(
        (report.inserted, report.quota_updates, report.skipped_lines),
        (0, 1, 2)
    );
    let quota_state = quota::get(&db, Client::Codex.name(), None).unwrap();
    let snapshot = quota_state.snapshot.unwrap();
    assert!(!quota_state.authorized);
    assert_eq!(snapshot.source, QuotaSource::Local);
    assert_eq!(snapshot.fetched_at_ms, 1_000_000);
    assert_eq!(snapshot.windows[0].used_ratio, Some(0.105));
    assert_eq!(snapshot.windows[0].period_ms, Some(18_000_000));
    assert_eq!(snapshot.windows[1].used_ratio, Some(0.0));
    assert!(matches!(
        QuotaStatus::at(Some(&snapshot), 1_999_999),
        QuotaStatus::Available
    ));
    assert!(matches!(
        QuotaStatus::at(Some(&snapshot), 2_000_000),
        QuotaStatus::Expired
    ));

    fs::write(&p, good + &different_bucket + &invalid + &latest).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().quota_updates, 1);
    assert_eq!(
        quota::get(&db, Client::Codex.name(), None)
            .unwrap()
            .snapshot
            .unwrap()
            .windows[0]
            .used_ratio,
        Some(0.25)
    );
    assert_eq!(refresh(&mut db, true).unwrap().quota_updates, 0);
    assert!(
        quota::get(&db, Client::Codex.name(), Some("other-account"))
            .unwrap()
            .snapshot
            .is_none()
    );
    assert!(summary(&db).is_empty());
    let before = state(&p);
    assert_eq!(refresh(&mut db, true).unwrap().quota_updates, 0);
    assert_eq!(state(&p), before);
    drop(db);
    let dump = fs::read(index).unwrap();
    for value in ["PRIVATE_TOOL_SENTINEL", "PRIVATE_QUOTA_SENTINEL"] {
        assert!(!dump.windows(value.len()).any(|w| w == value.as_bytes()));
    }
}

#[test]
fn same_client_alias_retains_the_established_instance() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let first = add(&db, tmp.path(), Client::ClaudeCode);
    fs::write(&first, claude(1)).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);

    let root = tmp.path().join("second-claude");
    let alias = root.join("projects/alias.jsonl");
    fs::create_dir_all(alias.parent().unwrap()).unwrap();
    fs::hard_link(&first, &alias).unwrap();
    let mut alias_agent = resources::agents(&db).unwrap().pop().unwrap();
    alias_agent.id = "A-earlier-instance".into();
    alias_agent.root = root.to_str().unwrap().into();
    db.execute(
        "INSERT INTO agents VALUES(?,?)",
        params![alias_agent.id, serde_json::to_string(&alias_agent).unwrap()],
    )
    .unwrap();

    use std::io::Write;
    File::options()
        .append(true)
        .open(&alias)
        .unwrap()
        .write_all(claude(2).as_bytes())
        .unwrap();
    let report = refresh(&mut db, false).unwrap();
    assert_eq!(
        (
            report.scanned_files,
            report.inserted,
            report.ambiguous_files
        ),
        (1, 1, 0)
    );
    let rows = summary(&db);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].bucket.as_deref(), Some(Client::ClaudeCode.name()));
    assert_eq!(rows[0].requests, 2);
}

#[test]
fn harness_native_generations_fork_replay_and_concatenated_frames() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let dummy = add(&db, tmp.path(), Client::DeepSeekHarness);
    let path = dummy.with_file_name("session.v3.jsonl.zstd");
    let header = json!({"type":"session","id":"dsh-1","version":3,"isSeeded":true,"cwd":"known"});
    let message = |seq, id: &str| {
        json!({"type":"assistant/message","seq":seq,"time":seq+12,
        "data":{"message":{"id":id,"content":"PRIVATE_REPLY","source":{"model":"model-1"}},
        "usage":{"inputTokens":45,"cacheReadTokens":90,"cacheWriteTokens":15,"outputTokens":30,"reasoningTokens":12,"totalTokens":180}}})
    };
    let marker = json!({"type":"session/end-seed","seq":2,"time":2,"data":{"inherited":true}});
    let frame = |s: String| zstd::stream::encode_all(s.as_bytes(), 1).unwrap();
    let old = dummy.with_file_name("session.jsonl");
    fs::write(
        &old,
        format!(
            "{}\n{}\n",
            json!({"type":"session","version":0,"id":"old"}),
            message(1, "unused")
        ),
    )
    .unwrap();
    let mut data = frame(format!("{header}\n{}\n{marker}\n", message(1, "copied")));
    data.extend(frame(format!(
        "{}\n{}\n{}\n",
        message(3, "own"),
        message(4, "own"),
        message(5, "copied")
    )));
    fs::write(&path, &data).unwrap();
    let before = state(&path);
    let result = refresh(&mut db, false).unwrap();
    assert_eq!(
        (
            result.inserted,
            result.unreadable_sessions,
            result.scanned_files
        ),
        (1, 0, 1)
    );
    assert_eq!(before, state(&path));
    let a = summary(&db).pop().unwrap();
    assert_eq!(a.models, ["model-1"]);
    assert_eq!(
        (
            a.input_uncached,
            a.cache_hits,
            a.cache_input,
            a.output_total,
            a.reasoning
        ),
        (Some(45), Some(90), Some(150), Some(30), Some(12))
    );
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let tail = frame(format!("{}\n", message(6, "second")));
    data.extend(&tail[..tail.len() - 1]);
    fs::write(&path, &data).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().unreadable_sessions, 1);
    assert_eq!(summary(&db)[0].requests, 1);
    data.push(*tail.last().unwrap());
    fs::write(&path, &data).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    assert_eq!(summary(&db)[0].requests, 2);
    fs::write(
        dummy.with_file_name("session.v3.jsonl"),
        format!("{header}\n"),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, true).unwrap().ambiguous_files, 2);
    drop(db);
    assert!(
        !fs::read(tmp.path().join("index.db"))
            .unwrap()
            .windows(b"PRIVATE_REPLY".len())
            .any(|v| v == b"PRIVATE_REPLY")
    );
}

#[test]
fn harness_raw_session_does_not_commit_torn_or_inconsistent_usage() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let path = add(&db, tmp.path(), Client::DeepSeekHarness).with_file_name("session.jsonl");
    let header = json!({"type":"session","id":"demo","version":0,"seedLength":1});
    let message = |seq, reason| json!({"type":"assistant/message","seq":seq,"time":123,"data":{"message":{},"usage":{"inputTokens":8,"outputTokens":2,"reasoningTokens":reason}}});
    let ready = format!("{header}\n{}\n{}\n", message(0, 0), message(1, 1));
    for broken in [format!("{ready}{{"), format!("{ready}{}\n", message(2, 3))] {
        fs::write(&path, broken).unwrap();
        assert_eq!(refresh(&mut db, false).unwrap().unreadable_sessions, 1);
        assert!(summary(&db).is_empty());
    }
    fs::write(&path, ready).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    let t = summary(&db).pop().unwrap();
    assert_eq!(
        (t.cache_samples, t.output_total, t.reasoning),
        (0, Some(2), Some(1))
    );
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 0);
}

#[test]
fn codex_thread_totals_survive_model_switch_resume_and_atomic_copy() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("index.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    let file = add(&db, tmp.path(), Client::Codex);
    let meta = json!({"type":"session_meta","payload":{"id":"thread-1"}});
    let context = |model: &str| json!({"type":"turn_context","payload":{"model":model,"cwd":"not-registered","turn_id":"turn"}});
    let counters = |n| json!({"input_tokens":100*n,"cached_input_tokens":20*n,"cache_write_input_tokens":5*n,"output_tokens":10*n,"reasoning_output_tokens":3*n});
    let token = |time, n| json!({"type":"event_msg","timestamp":time,"payload":{"type":"token_count","info":{"total_token_usage":counters(n)}}});
    let response = json!({"type":"token_usage_record","timestamp":100,"payload":{"thread_id":"thread-1","response_id":"resp-1","turn_id":"turn",
        "model":"first","usage":counters(1),"thread_token_usage":counters(1)}});
    let padding = json!({"type":"response_item","payload":"x".repeat(70_000)});
    fs::write(
        &file,
        format!(
            "{meta}\n{response}\n{}\n{}\n{padding}\n",
            token(101, 1),
            context("second")
        ),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    let reroute = json!({"type":"event_msg","payload":{"type":"model_reroute","from_model":"second","to_model":"third"}});
    let mut log = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(log, "{}\n{reroute}", token(200, 3)).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    writeln!(log, "{}", token(300, 4)).unwrap();
    drop(log);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    let rows = groups(
        &db,
        UsageQuery {
            start_ms: 0,
            end_ms: 500,
            source_key: None,
            instance_id: None,
            client_family: None,
            client_instance: None,
            model: None,
            order_by_tokens: None,
            weekday_hour: None,
            project_id: None,
            account_id: None,
            dimension: UsageDimension::Model,
            utc_offset_minutes: 0,
        },
        None,
        None,
    )
    .unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| (r.bucket.as_deref().unwrap(), r.output_total.unwrap()))
            .collect::<Vec<_>>(),
        [("first", 10), ("second", 20), ("third", 10)]
    );
    fs::copy(&file, file.with_file_name("copied.jsonl")).unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 0);
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let t = summary(&db).pop().unwrap();
    assert_eq!(
        (
            t.requests,
            t.input_uncached,
            t.cache_read,
            t.cache_write,
            t.cache_input,
            t.output_total
        ),
        (3, Some(300), Some(80), Some(20), Some(400), Some(40))
    );
}

#[test]
fn codex_stale_mirror_does_not_reset_a_response_baseline() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("index.db");
    let mut db = crate::storage::open(&db_path).unwrap();
    let file = add(&db, tmp.path(), Client::Codex);
    let meta = json!({"type":"session_meta","payload":{"id":"thread"}});
    let context =
        json!({"type":"turn_context","payload":{"model":"fixture-model","turn_id":"turn"}});
    let counters =
        |n| json!({"input_tokens":100*n,"cached_input_tokens":70*n,"output_tokens":10*n});
    let response = |time, id, n| {
        let mut thread = counters(n);
        thread["cache_write_input_tokens"] = json!(0);
        json!({"type":"token_usage_record","timestamp":time,
            "payload":{"thread_id":"thread","response_id":id,"model":"fixture-model",
                "usage":counters(1),"thread_token_usage":thread}})
    };
    let mirror = |time, n| {
        json!({"type":"event_msg","timestamp":time,
        "payload":{"type":"token_count","info":{"total_token_usage":counters(n)}}})
    };
    fs::write(
        &file,
        format!(
            "{meta}\n{context}\n{}\n{}\n{}\n{}\n{}\n",
            response(10, "r1", 1),
            mirror(11, 1),
            response(20, "r2", 2),
            mirror(21, 2),
            mirror(22, 1)
        ),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 2);
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    let mut log = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(
        log,
        "{}\n{}\n{}",
        mirror(23, 1),
        mirror(30, 2),
        mirror(40, 3)
    )
    .unwrap();
    drop(log);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 0);
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let total = summary(&db).pop().unwrap();
    assert_eq!(
        (
            total.requests,
            total.input_uncached,
            total.cache_read,
            total.output_total
        ),
        (3, Some(90), Some(210), Some(30))
    );
}

#[test]
fn codex_zero_then_cache_split_keeps_original_counter_identity() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let file = add(&db, tmp.path(), Client::Codex);
    let line = |time, input, write: Option<u32>| {
        json!({"type":"event_msg","timestamp":time,"payload":{"type":"token_count",
            "thread_id":"thread","turn_id":"turn","info":{"total_token_usage":{
                "input_tokens":input,"cached_input_tokens":0,"cache_write_input_tokens":write,
                "output_tokens":0}}}})
    };
    // The old counter had no cache-write split. Adding it cannot trigger
    // a reset of the inclusive input or a duplicate of an old snapshot.
    fs::write(
        &file,
        format!("{}\n{}\n", line(10, 0, None), line(20, 100, None)),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 2);
    let mut log = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(log, "{}", line(30, 105, Some(30))).unwrap();
    drop(log);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 1);
    let before = summary(&db).pop().unwrap();
    assert_eq!((before.requests, before.cache_input), (3, Some(105)));
    fs::write(
        &file,
        format!(
            "{}\n{}\n{}\n",
            line(10, 0, Some(0)),
            line(20, 100, Some(30)),
            line(30, 105, Some(30))
        ),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let after = summary(&db).pop().unwrap();
    assert_eq!((after.requests, after.cache_input), (3, Some(105)));
}

#[test]
fn codex_turn_history_backfills_once_and_keeps_request_evidence_separate() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("index.db");
    let mut db = crate::storage::open(&path).unwrap();
    let file = add(&db, tmp.path(), Client::Codex);
    let meta = json!({"type":"session_meta","payload":{"id":"thread"}});
    let response = |n, turn: &str, total, model: &str| {
        json!({"type":"token_usage_record","timestamp":n*100,
        "payload":{"thread_id":"thread","turn_id":turn,"response_id":format!("r{n}"),"model":model,
        "usage":{"output_tokens":10},"turn_token_usage":{"output_tokens":total},"thread_token_usage":{"output_tokens":n*10}}})
    };
    let done = |turn: &str, duration, first| {
        json!({"type":"event_msg","payload":{"type":"task_complete",
        "turn_id":turn,"duration_ms":duration,"time_to_first_token_ms":first,"last_agent_message":"DO_NOT_INDEX_ME"}})
    };
    fs::write(
        &file,
        format!(
            "{meta}\n{}\n{}\n{}\n{}\n",
            response(1, "a", 10, "m1"),
            response(2, "a", 20, "m2"),
            done("a", 2000, 150),
            response(3, "b", 10, "m1")
        ),
    )
    .unwrap();
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 3);
    db.execute_batch("DROP INDEX usage_record_turn; DROP TABLE usage_turns; ALTER TABLE usage_records DROP COLUMN turn_output;
        ALTER TABLE usage_records DROP COLUMN turn_id; ALTER TABLE usage_cursors DROP COLUMN turns_indexed;
        PRAGMA user_version=11;").unwrap();
    drop(db);
    let mut db = crate::storage::open(&path).unwrap();
    assert_eq!(summary(&db)[0].turn_samples, 0);
    let before = state(&file);
    assert_eq!(refresh(&mut db, false).unwrap().inserted, 0);
    assert_eq!(before, state(&file));
    let row = &summary(&db)[0];
    assert_eq!(
        (row.requests, row.output_total, row.unavailable),
        (3, Some(30), 3)
    );
    assert_eq!(
        (row.avg_ttft_ms, row.measured_tps, row.estimated_tps),
        (None, None, None)
    );
    assert_eq!(
        (
            row.turn_samples,
            row.avg_turn_ms,
            row.avg_turn_ttft_ms,
            row.turn_tps
        ),
        (1, Some(2000.), Some(150.), Some(10.))
    );
    let mut scope = super::super::query::whole_session();
    scope.dimension = UsageDimension::Model;
    assert!(
        groups(&db, scope, None, None)
            .unwrap()
            .iter()
            .all(|r| r.turn_samples == 0)
    );
    let mut out = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(
        out,
        "{}\n{}\n{}",
        done("b", 4000, 5000),
        done("b", 4000, 5000),
        done("c", 0, 0)
    )
    .unwrap();
    drop(out);
    for (round, full) in [false, false, true].into_iter().enumerate() {
        let report = refresh(&mut db, full).unwrap();
        assert_eq!(report.inserted, 0);
        if round == 0 {
            // A task_complete can change performance without new requests.
            assert!(report.existing_records_changed);
        }
        let row = &summary(&db)[0];
        assert_eq!(
            (
                row.turn_samples,
                row.turn_ttft_samples,
                row.avg_turn_ms,
                row.avg_turn_ttft_ms,
                row.turn_tps
            ),
            (2, 1, Some(3000.), Some(150.), Some(5.))
        );
        assert_eq!((row.requests, row.output_total), (3, Some(30)));
    }
    let mut scope = super::super::query::whole_session();
    scope.end_ms = 200;
    let scoped = session_performance(
        &db,
        json!([Client::Codex.name(), "thread"]).to_string(),
        Some(scope),
        0,
    )
    .unwrap();
    assert_eq!(scoped.summary.unwrap().turn_samples, 0);
    clear(
        &mut db,
        ClearScope {
            start_ms: 200,
            end_ms: 201,
            source_key: None,
            session_id: None,
        },
    )
    .unwrap();
    assert_eq!(refresh(&mut db, true).unwrap().inserted, 0);
    let row = &summary(&db)[0];
    assert_eq!(
        (
            row.requests,
            row.output_total,
            row.turn_samples,
            row.turn_tps
        ),
        (2, Some(20), 1, Some(2.5))
    );
    drop(db);
    assert!(!String::from_utf8_lossy(&fs::read(path).unwrap()).contains("DO_NOT_INDEX_ME"));
}

#[test]
fn live_events_follow_codex_activity_before_usage_and_after_abort() {
    use std::io::Write;
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("test.db")).unwrap();
    let file = add(&db, tmp.path(), Client::Codex);
    let meta = json!({"type":"session_meta","payload":{"id":"demo"}});
    let event = |kind: &str, n| json!({"timestamp":n,"type":"event_msg","payload":{"type":kind,"turn_id":"t"}});
    fs::write(&file, format!("{meta}\n{}\n", event("task_started", 200))).unwrap();
    let report = refresh(&mut db, false).unwrap();
    assert_eq!(report.inserted, 0);
    assert_eq!(
        report.activity.values().next().unwrap().phase,
        live::Phase::Started
    );
    assert!(
        serde_json::to_value(&report)
            .unwrap()
            .get("activity")
            .is_none()
    );
    let mut out = fs::OpenOptions::new().append(true).open(&file).unwrap();
    writeln!(out, "{}", event("turn_aborted", 350)).unwrap();
    drop(out);
    let report = refresh(&mut db, false).unwrap();
    assert_eq!(
        report.activity.values().next().unwrap().phase,
        live::Phase::Aborted
    );
    assert!(refresh(&mut db, false).unwrap().activity.is_empty());
}

#[test]
fn known_append_scans_only_dirty_stream_and_rotation_falls_back() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&dir.path().join("db")).unwrap();
    let path = add(&db, dir.path(), Client::ClaudeCode);
    fs::write(&path, claude(1)).unwrap();
    for i in 2..102 {
        fs::write(path.with_file_name(format!("archive-{i}.jsonl")), "").unwrap();
    }
    let initial = refresh(&mut db, false).unwrap();
    assert_eq!(initial.scanned_files, 101);
    assert_eq!(initial.inserted, 1);
    let dirty = BTreeSet::from([path.clone()]);
    fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .unwrap()
        .write_all(claude(2).as_bytes())
        .unwrap();
    let append = refresh_paths(&mut db, false, Some(&dirty)).unwrap();
    assert_eq!((append.scanned_files, append.inserted), (1, 1));
    assert_eq!(summary(&db)[0].requests, 2);
    // A different physical stream at the old pathname must not inherit the old
    // cursor, even when presented as a generic Modify event.
    fs::rename(&path, path.with_file_name("rotated.jsonl")).unwrap();
    fs::write(&path, claude(3)).unwrap();
    let rotated = refresh_paths(&mut db, false, Some(&dirty)).unwrap();
    assert_eq!((rotated.scanned_files, rotated.inserted), (102, 1));
    assert_eq!(summary(&db)[0].requests, 3);
    fs::hard_link(&path, path.with_file_name("alias.jsonl")).unwrap();
    let hardlink = refresh_paths(&mut db, false, Some(&dirty)).unwrap();
    assert!(hardlink.scanned_files > 1);
    assert_eq!(summary(&db)[0].requests, 3);
}
