use super::{ingest::*, *};
use crate::{quota::*, storage};
use std::{
    cell::Cell,
    fs::{self, File},
};
fn source() -> Source<'static> {
    Source {
        source_key: "stream",
        instance_id: "agent",
    }
}
fn record(n: i64) -> SourceRecord {
    SourceRecord {
        legacy_key: None,
        record_key: n.to_string(),
        session_id: "s".into(),
        occurred_at_ms: n,
        model: Some("m".into()),
        project_id: Some("unknown".into()),
        account_id: None,
        semantics: TokenSemantics::CodexDeltaOrSnapshot,
        delta: Some(Tokens {
            output_total: Some(n),
            ..Tokens::default()
        }),
        snapshot: None,
        request_duration_ms: None,
        ttft_ms: None,
        generation_ms: None,
    }
}
fn cursor(n: i64) -> CursorUpdate {
    CursorUpdate {
        file_id: "a".into(),
        byte_offset: 10,
        last_size: 10,
        last_mtime: 1,
        generation: 0,
        revision: n,
        checkpoint: vec![],
        restart: false,
    }
}
fn query() -> UsageQuery {
    UsageQuery {
        start_ms: 0,
        end_ms: 100,
        source_key: None,
        instance_id: None,
        client_family: None,
        client_instance: None,
        model: None,
        order_by_tokens: None,
        weekday_hour: None,
        project_id: None,
        account_id: None,
        dimension: UsageDimension::Session,
        utc_offset_minutes: 0,
    }
}
fn totals(db: &Connection) -> UsageGroup {
    groups(db, query(), None, None).unwrap().pop().unwrap()
}

#[test]
fn session_performance_matches_scoped_aggregates_and_deduplicates() {
    let temp = tempfile::tempdir().unwrap();
    let log = temp.path().join("sample");
    fs::write(&log, "a\nb\nc\nd\n").unwrap();
    let mut db = storage::open(&temp.path().join("index.db")).unwrap();
    let parse = |_: u64, bytes: &[u8]| {
        let (at, output, duration, ttft, generation) = match bytes[0] {
            b'a' => (1, 200, Some(5000), Some(1000), Some(4000)),
            b'b' => (2, 100, Some(3000), Some(2000), Some(1000)),
            b'c' => (3, 150, Some(5000), None, None),
            _ => (4, 90, None, None, None),
        };
        let mut row = record(at);
        row.delta.as_mut().unwrap().output_total = Some(output);
        row.request_duration_ms = duration;
        row.ttft_ms = ttft;
        row.generation_ms = generation;
        Ok(Some(row))
    };
    let key = r#"["stream","s"]"#;
    for _ in 0..2 {
        scan(&mut db, source(), &mut File::open(&log).unwrap(), parse).unwrap();
        let performance = session_performance(&db, key.into(), None, 0).unwrap();
        let summary = performance.summary.unwrap();
        assert_eq!(
            (
                summary.output_total,
                summary.measured_samples,
                summary.requests
            ),
            (Some(540), 2, 4)
        );
        assert_eq!(
            (
                summary.measured_tps,
                summary.estimated_tps,
                summary.avg_ttft_ms
            ),
            (Some(60.0), Some(30.0), Some(1500.0))
        );
        assert!((summary.avg_request_ms.unwrap() - 4333.333333333333).abs() < 0.001);
        assert_eq!(
            performance.records[0].evidence,
            PerformanceEvidence::HistoricalUnknown
        );
        assert_eq!(performance.records[1].speed, Some(30.0));
        let recent = recent_codex_performance(&db).unwrap().unwrap();
        assert_eq!(
            (
                recent.session_key.as_str(),
                recent.record.output_tokens,
                recent.record.speed
            ),
            (key, Some(90), None)
        );
    }
    let mut scope = query();
    scope.end_ms = 3;
    let scoped = session_performance(&db, key.into(), Some(scope), 0).unwrap();
    assert_eq!(scoped.summary.unwrap().requests, 2);
    assert_eq!(scoped.records.len(), 2);
    assert_eq!(
        session_performance(&db, r#"["stream", "s"]"#.into(), None, 0)
            .unwrap()
            .summary
            .unwrap()
            .requests,
        4
    );
    assert!(
        session_performance(&db, r#"["other","s"]"#.into(), None, 0)
            .unwrap()
            .records
            .is_empty()
    );
}
#[test]
fn incremental() {
    let tmp = tempfile::tempdir().unwrap();
    let p = tmp.path().join("log");
    let path = tmp.path().join("skills.db");
    let mut db = storage::open(&path).unwrap();
    let read = |db: &mut Connection, path: &std::path::Path| {
        scan(db, source(), &mut File::open(path).unwrap(), |_, line| {
            Ok(Some(record((line[0] - b'0') as i64)))
        })
        .unwrap()
    };
    fs::write(&p, "1 CONVERSATION_BODY_SENTINEL\n2").unwrap();
    assert_eq!(read(&mut db, &p), 1);
    fs::write(&p, "1 CONVERSATION_BODY_SENTINEL\n2\n").unwrap();
    assert_eq!(read(&mut db, &p), 1);
    let alias = tmp.path().join("alias");
    fs::hard_link(&p, &alias).unwrap();
    assert_eq!(read(&mut db, &alias), 0);
    fs::rename(&p, tmp.path().join("old")).unwrap();
    for data in ["2\n3\n", "4\n", "5\n"] {
        fs::write(&p, data).unwrap();
        assert_eq!(read(&mut db, &p), 1);
    }
    assert_eq!(totals(&db).output_total, Some(15));
    assert_eq!(read(&mut db, &p), 0);
    clear(
        &mut db,
        ClearScope {
            start_ms: 2,
            end_ms: 5,
            source_key: Some("stream".into()),
            session_id: Some("s".into()),
        },
    )
    .unwrap();
    db.execute_batch("DELETE FROM usage_records;DELETE FROM usage_cursors")
        .unwrap();
    fs::write(&p, "1\n2\n3\n4\n5\n6\n").unwrap();
    assert_eq!(read(&mut db, &p), 3);
    assert_eq!(totals(&db).output_total, Some(12));
    let json = serde_json::to_string(&totals(&db)).unwrap();
    drop(db);
    assert!(!json.contains("CONVERSATION_BODY_SENTINEL"));
    assert!(
        !String::from_utf8_lossy(&fs::read(path).unwrap()).contains("CONVERSATION_BODY_SENTINEL")
    );
}
#[test]
fn rollback_and_snapshot() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let mut db = storage::open(&path).unwrap();
    let mut invalid = record(-1);
    invalid.record_key.clear();
    assert!(ingest_batch(&mut db, source(), cursor(0), vec![record(1), invalid]).is_err());
    drop(db);
    let mut db = storage::open(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM usage_cursors", [], |r| r
            .get::<_, u32>(0))
            .unwrap(),
        0
    );
    let rows = [10, 15, 2]
        .into_iter()
        .enumerate()
        .map(|(i, n)| {
            let mut r = record(i as i64);
            r.snapshot = Some(Tokens {
                output_total: Some(n),
                ..Tokens::default()
            });
            r.delta = (i == 1).then_some(Tokens {
                output_total: Some(5),
                ..Tokens::default()
            });
            r
        })
        .collect();
    assert_eq!(ingest_batch(&mut db, source(), cursor(0), rows).unwrap(), 3);
    assert_eq!(totals(&db).output_total, Some(17));
    assert_eq!(
        db.query_row("SELECT generation FROM usage_cursors", [], |r| r
            .get::<_, i32>(0))
            .unwrap(),
        1
    );
    assert!(matches!(
        ingest_batch(&mut db, source(), cursor(0), vec![record(8)]),
        Err(UsageError::StaleCursor)
    ));
}
#[test]
fn metrics() {
    let mut db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let mut a = record(10);
    a.generation_ms = Some(1000);
    a.semantics = TokenSemantics::ClaudeUncachedSplit;
    a.delta = Some(Tokens {
        input_uncached: Some(1),
        cache_read: Some(2),
        cache_write: Some(3),
        output_total: Some(10),
        reasoning: None,
    });
    let mut b = record(20);
    b.generation_ms = Some(4000);
    b.semantics = TokenSemantics::DeepSeekInclusivePrompt;
    b.delta = Some(Tokens {
        input_uncached: Some(5),
        cache_read: Some(7),
        cache_write: None,
        output_total: Some(20),
        reasoning: Some(4),
    });
    let mut c = record(30);
    c.request_duration_ms = Some(2000);
    ingest_batch(
        &mut db,
        source(),
        cursor(0),
        vec![a, b, c, record(40), record(100)],
    )
    .unwrap();
    let t = totals(&db);
    assert_eq!(
        (t.measured_tps, t.estimated_tps, t.unavailable),
        (Some(6.), Some(15.), 1)
    );
    assert_eq!(t.project_id, None);
    assert_eq!(t.avg_ttft_ms, None);
    assert_eq!(
        (
            t.input_uncached,
            t.cache_read,
            t.cache_write,
            t.output_total,
            t.reasoning
        ),
        (Some(6), Some(9), Some(3), Some(100), Some(4))
    );
    assert_eq!(
        session(&db, t.bucket.unwrap()).unwrap().unwrap().requests,
        5
    );
    for dimension in [
        UsageDimension::Trend,
        UsageDimension::Heatmap,
        UsageDimension::Model,
        UsageDimension::Agent,
        UsageDimension::Project,
        UsageDimension::Account,
    ] {
        assert_eq!(
            groups(
                &db,
                UsageQuery {
                    dimension,
                    ..query()
                },
                None,
                None
            )
            .unwrap()[0]
                .requests,
            4
        );
    }
}
#[test]
fn authorization() {
    struct Mock(Cell<u32>);
    impl QuotaTransport for Mock {
        fn fetch(&self, _: &str, _: Option<&str>) -> Result<Snapshot, QuotaError> {
            self.0.set(self.0.get() + 1);
            let _credential = "QUOTA_SECRET_SENTINEL";
            Ok(Snapshot {
                source: QuotaSource::Official,
                windows: vec![QuotaWindow {
                    used_ratio: None,
                    period_ms: None,
                    reset_at_ms: None,
                    ..Default::default()
                }],
                fetched_at_ms: 7,
                expires_at_ms: None,
            })
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = storage::open(&path).unwrap();
    let mock = Mock(Cell::new(0));
    assert!(matches!(
        refresh(&db, "a", None, &mock),
        Err(QuotaError::AuthorizationRequired)
    ));
    assert_eq!(mock.0.get(), 0);
    authorize(&db, "a", true).unwrap();
    refresh(&db, "a", None, &mock).unwrap();
    assert!(matches!(
        refresh(&db, "a", None, &Offline),
        Err(QuotaError::ProviderUnavailable)
    ));
    authorize(&db, "a", false).unwrap();
    assert!(refresh(&db, "a", None, &mock).is_err());
    assert_eq!(mock.0.get(), 1);
    let state = get(&db, "a", None).unwrap();
    assert!(
        !serde_json::to_string(&state)
            .unwrap()
            .contains("QUOTA_SECRET_SENTINEL")
    );
    assert_eq!(state.snapshot.unwrap().fetched_at_ms, 7);
    drop(db);
    assert!(!String::from_utf8_lossy(&fs::read(path).unwrap()).contains("QUOTA_SECRET_SENTINEL"));
}
#[test]
fn migration_v6() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("db");
    let db = storage::open(&path).unwrap();
    db.execute_batch("INSERT INTO library_root VALUES(1,'keep');DROP TABLE usage_turns; DROP TABLE document_templates; DROP TABLE instruction_templates; DROP TABLE project_documents; DROP TABLE mcp_distributions; DROP TABLE registered_folders; DROP VIEW usage_sessions; DROP TABLE usage_records; DROP TABLE usage_baselines; DROP TABLE usage_cursors; DROP TABLE usage_sources; DROP TABLE usage_exclusions; DROP TABLE quota_authorizations; DROP TABLE quota_snapshots; PRAGMA user_version=6;CREATE TABLE quota_snapshots(x)").unwrap();
    drop(db);
    assert!(storage::open(&path).is_err());
    let db = Connection::open(&path).unwrap();
    assert!(db.prepare("SELECT * FROM usage_sources").is_err());
    db.execute_batch("DROP TABLE quota_snapshots").unwrap();
    drop(db);
    for _ in 0..2 {
        let db = storage::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT path FROM library_root", [], |r| r
                .get::<_, String>(0))
                .unwrap(),
            "keep"
        );
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, u32>(0))
                .unwrap(),
            13
        );
    }
}

#[test]
fn unassigned_records_are_filtered_before_session_grouping_and_paging() {
    let mut db = storage::open(std::path::Path::new(":memory:")).unwrap();
    db.execute("INSERT INTO registered_projects VALUES('known')", [])
        .unwrap();
    let records = (1..=55)
        .map(|i| {
            let mut r = record(i);
            r.session_id = if i == 3 { "1".into() } else { i.to_string() };
            if i > 2 {
                r.project_id = Some("known".into());
            }
            r
        })
        .collect();
    ingest_batch(&mut db, source(), cursor(0), records).unwrap();
    let mut q = query();
    q.project_id = Some("unassigned".into());
    let rows = groups(&db, q, Some(0), None).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.iter().map(|r| r.output_total.unwrap()).sum::<i64>(), 3);
}

#[cfg(windows)]
#[test]
fn registered_windows_cwd_matches_on_full_rescan() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = storage::open(&tmp.path().join("index.db")).unwrap();
    let cwd = tmp.path().join("Demo");
    fs::create_dir(&cwd).unwrap();
    let mut r = record(1);
    r.project_id = Some(
        cwd.to_str()
            .unwrap()
            .to_uppercase()
            .replace('\\', "/")
            .into(),
    );
    ingest_batch(&mut db, source(), cursor(0), vec![r]).unwrap();
    assert_eq!(totals(&db).project_id, None);
    let p = crate::resources::inventory::register_project(&db, &cwd).unwrap();
    let mut r = record(1);
    r.project_id = Some(
        cwd.to_str()
            .unwrap()
            .to_uppercase()
            .replace('\\', "/")
            .into(),
    );
    let mut replay = cursor(1);
    replay.restart = true;
    assert_eq!(ingest_batch(&mut db, source(), replay, vec![r]).unwrap(), 0);
    assert_eq!(totals(&db).project_id.as_deref(), Some(p.root()));
    assert_eq!(totals(&db).requests, 1);
}

#[test]
fn quota_refresh_checks_revocation_before_storing_a_response() {
    struct Revoke<'a>(&'a Connection);
    impl QuotaTransport for Revoke<'_> {
        fn fetch(&self, id: &str, _: Option<&str>) -> Result<Snapshot, QuotaError> {
            authorize(self.0, id, false)?;
            Ok(Snapshot {
                source: QuotaSource::Official,
                windows: vec![],
                fetched_at_ms: 10,
                expires_at_ms: None,
            })
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let db = storage::open(&tmp.path().join("db")).unwrap();
    let original = Snapshot {
        source: QuotaSource::Local,
        windows: vec![QuotaWindow {
            used_ratio: Some(0.1),
            period_ms: Some(100),
            reset_at_ms: Some(100),
            ..Default::default()
        }],
        fetched_at_ms: 5,
        expires_at_ms: Some(100),
    };
    assert!(store_local(&db, "a", &original).unwrap());
    authorize(&db, "a", true).unwrap();
    assert!(matches!(
        refresh(&db, "a", None, &Revoke(&db)),
        Err(QuotaError::AuthorizationRequired)
    ));
    let state = get(&db, "a", None).unwrap();
    assert!(!state.authorized);
    assert_eq!(state.snapshot.unwrap().fetched_at_ms, 5);
    assert!(matches!(
        get(&db, "a", Some("")),
        Err(QuotaError::InvalidAccount)
    ));
    assert!(matches!(
        registered(&db, "missing"),
        Err(QuotaError::InvalidInstance)
    ));
}

#[test]
fn weighted_cache_and_performance_use_only_eligible_samples() {
    let mut db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let mut codex = record(1);
    codex.delta = Some(Tokens {
        input_uncached: Some(200),
        cache_read: Some(800),
        output_total: Some(100),
        reasoning: Some(30),
        cache_write: None,
    });
    codex.generation_ms = Some(2000);
    codex.ttft_ms = Some(400);
    codex.request_duration_ms = Some(2400);
    let mut claude = record(2);
    claude.delta = Some(Tokens {
        input_uncached: Some(100),
        cache_read: Some(200),
        cache_write: Some(200),
        output_total: Some(900),
        reasoning: None,
    });
    claude.semantics = TokenSemantics::ClaudeUncachedSplit;
    claude.generation_ms = Some(10000);
    let mut missing = record(3);
    missing.model = None;
    missing.delta = Some(Tokens {
        input_uncached: Some(1000),
        cache_read: Some(900),
        output_total: Some(200),
        ..Tokens::default()
    });
    missing.semantics = TokenSemantics::ClaudeUncachedSplit;
    missing.request_duration_ms = Some(5000);
    let mut zero = record(4);
    zero.delta = Some(Tokens {
        input_uncached: Some(0),
        cache_read: Some(0),
        output_total: Some(0),
        ..Tokens::default()
    });
    ingest_batch(
        &mut db,
        source(),
        cursor(0),
        vec![codex, claude, missing, zero],
    )
    .unwrap();
    let t = totals(&db);
    assert_eq!(
        (t.cache_hits, t.cache_input, t.cache_samples, t.requests),
        (Some(1000), Some(1500), 2, 4)
    );
    assert_eq!(t.complete_tokens, 3);
    assert_eq!(
        (t.measured_samples, t.estimated_samples, t.unavailable),
        (2, 1, 1)
    );
    assert_eq!((t.ttft_samples, t.duration_samples), (1, 2));
    assert_eq!(t.measured_tps, Some(1000.0 / 12.0));
    assert_eq!(t.estimated_tps, Some(40.0));
    let unknown = groups(
        &db,
        UsageQuery {
            model: Some(String::new()),
            ..query()
        },
        Some(0),
        None,
    )
    .unwrap();
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        (
            unknown[0].requests,
            unknown[0].cache_hits,
            unknown[0].cache_input
        ),
        (1, None, None)
    );
    let mut no_hits = record(5);
    no_hits.delta = Some(Tokens {
        input_uncached: Some(14),
        cache_read: Some(0),
        ..Tokens::default()
    });
    ingest_batch(&mut db, source(), cursor(1), vec![no_hits]).unwrap();
    let t = groups(
        &db,
        UsageQuery {
            start_ms: 5,
            ..query()
        },
        None,
        None,
    )
    .unwrap()
    .pop()
    .unwrap();
    assert_eq!(
        (t.cache_hits, t.cache_input, t.cache_samples),
        (Some(0), Some(14), 1)
    );
}

#[test]
fn session_order_is_applied_before_paging_and_utc_buckets_respect_boundaries() {
    let mut db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let records = (1..=51)
        .map(|i| {
            let mut r = record(i);
            r.session_id = format!("s{i}");
            r.delta.as_mut().unwrap().output_total = Some(100 - i);
            r
        })
        .collect();
    ingest_batch(&mut db, source(), cursor(0), records).unwrap();
    let page = |offset| {
        groups(
            &db,
            UsageQuery {
                order_by_tokens: Some(true),
                ..query()
            },
            Some(offset),
            None,
        )
        .unwrap()
    };
    assert_eq!(page(0).len(), 50);
    assert_eq!(page(0)[0].output_total, Some(99));
    assert_eq!(page(50)[0].output_total, Some(49));
    assert_eq!(
        groups(&db, query(), Some(0), None).unwrap()[0].output_total,
        Some(49)
    );
    let mut end = record(3_600_000);
    end.session_id = "next".into();
    ingest_batch(&mut db, source(), cursor(1), vec![end]).unwrap();
    let buckets = |dimension, end_ms| {
        groups(
            &db,
            UsageQuery {
                dimension,
                end_ms,
                ..query()
            },
            None,
            None,
        )
        .unwrap()
    };
    assert_eq!(buckets(UsageDimension::Hour, 3_600_000).len(), 1);
    let filtered = groups(
        &db,
        UsageQuery {
            weekday_hour: Some("4-01".into()),
            end_ms: 3_600_001,
            ..query()
        },
        Some(0),
        None,
    )
    .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].requests, 1);
    assert_eq!(filtered[0].output_total, Some(3_600_000));
    let hours = buckets(UsageDimension::Hour, 3_600_001);
    assert_eq!(hours[1].bucket.as_deref(), Some("1970-01-01T01"));
    assert_eq!(
        buckets(UsageDimension::Month, 3_600_001)[0]
            .bucket
            .as_deref(),
        Some("1970-01")
    );
}

#[test]
fn model_trend_is_filtered_per_bucket_and_includes_unassigned_usage() {
    let mut db = storage::open(std::path::Path::new(":memory:")).unwrap();
    let mut first = record(1);
    first.delta = Some(Tokens {
        input_uncached: Some(20),
        cache_read: Some(60),
        cache_write: Some(20),
        output_total: Some(30),
        reasoning: Some(9),
    });
    let mut unknown = record(2);
    unknown.model = None;
    let next = record(3_600_001);
    ingest_batch(&mut db, source(), cursor(0), vec![first, unknown, next]).unwrap();
    let hour = || UsageQuery {
        dimension: UsageDimension::Hour,
        end_ms: 3_600_002,
        ..query()
    };
    let all = model_buckets(&db, hour()).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].tokens, Some(2));
    assert_eq!(all[0].model, None);
    assert_eq!(all[1].tokens, Some(130));
    assert_eq!(all[2].bucket, "1970-01-01T01");
    let one = model_buckets(
        &db,
        UsageQuery {
            model: Some("m".into()),
            end_ms: 3_600_001,
            ..hour()
        },
    )
    .unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].tokens, Some(130));
    assert!(
        model_buckets(
            &db,
            UsageQuery {
                instance_id: Some("different".into()),
                ..hour()
            }
        )
        .unwrap()
        .is_empty()
    );
    assert!(model_buckets(&db, query()).is_err());
}

#[test]
fn session_detail_uses_composite_identity_and_retains_scoped_summary() {
    let db = storage::open(std::path::Path::new(":memory:")).unwrap();
    db.execute_batch("INSERT INTO usage_sources VALUES('source','instance'),('other','other-instance');
        INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,model,semantics,speed_quality,output_total)
        VALUES('source','r1','session',1,'a','CodexThread','Unavailable',5),
              ('source','r2','session',2,'b','CodexThread','Unavailable',7),
              ('other','r1','session',1,'a','CodexThread','Unavailable',200)").unwrap();
    assert!(session(&db, "invalid key".into()).unwrap().is_none());
    let key = serde_json::json!(["source", "session"]).to_string();
    let total = session(&db, key.clone()).unwrap().unwrap();
    assert_eq!((total.requests, total.output_total), (2, Some(12)));
    let performance = session_performance(
        &db,
        key,
        Some(UsageQuery {
            start_ms: 0,
            end_ms: 2,
            model: Some("a".into()),
            ..query()
        }),
        0,
    )
    .unwrap();
    assert_eq!(performance.records.len(), 1);
    assert_eq!(performance.summary.unwrap().output_total, Some(5));
}
