use super::*;
use crate::storage;

fn query() -> UsageQuery {
    UsageQuery {
        start_ms: 0,
        end_ms: 100,
        ..super::query::whole_session()
    }
}

fn fixture() -> Connection {
    let db = storage::open(std::path::Path::new(":memory:")).unwrap();
    db.execute_batch(
        "INSERT INTO usage_sources VALUES
            ('work','codex:work'), ('personal','codex:personal'), ('claude','claude-code:team'),
            ('agy','antigravity'), ('wb-cn','workbuddy:cn'), ('wb-ai','workbuddy:ai'),
            ('manual','kimi-code'), ('retired','retired-client');
         INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,model,project_id,
            account_id,semantics,input_uncached,output_total,cache_read,cache_write,reasoning,
            request_duration_ms,ttft_ms,effective_ms,speed_quality,turn_id)
         VALUES
            ('work','1','session-a',1,'m','P','work','CodexThread',50,40,50,NULL,10,1000,100,1000,'Measured','a'),
            ('personal','1','session-b',2,'m','P','personal','CodexThread',900,20,100,0,5,9000,900,9000,'Measured','b'),
            ('work','2','session-a',3,NULL,'P','work','CodexThread',NULL,5,NULL,NULL,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('work','3','outside',100,'m','P','work','CodexThread',0,200,0,0,0,NULL,NULL,NULL,'Unavailable',NULL),
            ('claude','1','session-c',1,'m','Q',NULL,'ClaudeUncachedSplit',10,30,0,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('agy','1','desktop',2,'m','P',NULL,'AntigravityDesktopSplit',10,20,0,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('agy','2','cli',3,'m','P',NULL,'AntigravityCliSplit',10,40,0,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('wb-cn','1','session-c',1,'m','P',NULL,'WorkBuddyInclusiveInput',0,7,0,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('wb-ai','1','session-c',1,'m','P',NULL,'WorkBuddyInclusiveInput',0,9,0,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('manual','1','session-m',1,'m','P',NULL,'KimiSplit',3,7,5,0,NULL,NULL,NULL,NULL,'Unavailable',NULL),
            ('retired','1','session-r',1,'m','P',NULL,'CodexThread',NULL,NULL,NULL,NULL,NULL,NULL,NULL,NULL,'Unavailable',NULL);
         INSERT INTO usage_turns VALUES
            ('work','session-a','a',1000,100,1),
            ('personal','session-b','b',9000,900,1);",
    )
    .unwrap();
    db
}

fn tokens(row: &UsageGroup) -> Option<i64> {
    [
        row.input_uncached,
        row.output_total,
        row.cache_read,
        row.cache_write,
    ]
    .into_iter()
    .flatten()
    .reduce(|a, b| a + b)
}

#[test]
fn family_totals_are_disjoint_and_weighted_from_records() {
    let db = fixture();
    let result = client_usage(&db, query()).unwrap();
    assert_eq!(result.clients.len(), 6);
    assert_eq!(result.instances.len(), 9);
    let codex = result
        .clients
        .iter()
        .find(|r| r.bucket.as_deref() == Some("codex"))
        .unwrap();
    assert_eq!(tokens(codex), Some(1165));
    assert_eq!(
        (codex.requests, codex.complete_tokens, codex.reasoning),
        (3, 2, Some(15))
    );
    assert_eq!(
        (codex.cache_hits, codex.cache_input, codex.cache_samples),
        (Some(150), Some(1100), 2)
    );
    assert_eq!(
        (
            codex.measured_tps,
            codex.measured_samples,
            codex.avg_ttft_ms
        ),
        (Some(6.0), 2, Some(500.0))
    );
    assert_eq!(
        (codex.turn_tps, codex.turn_samples, codex.avg_turn_ms),
        (Some(6.0), 2, Some(5000.0))
    );
    assert_eq!(codex.account_id, None);
    let retired = result
        .clients
        .iter()
        .find(|r| r.bucket.as_deref() == Some("instance:retired-client"))
        .unwrap();
    assert_eq!((tokens(retired), retired.complete_tokens), (None, 0));
    for parent in result.clients {
        let children: Vec<_> = result
            .instances
            .iter()
            .filter(|r| {
                let (family, _): (String, String) =
                    serde_json::from_str(r.bucket.as_ref().unwrap()).unwrap();
                Some(family) == parent.bucket
            })
            .collect();
        assert_eq!(
            children
                .iter()
                .filter_map(|r| tokens(r))
                .reduce(|a, b| a + b),
            tokens(&parent)
        );
        assert_eq!(
            children.iter().map(|r| r.requests).sum::<u32>(),
            parent.requests
        );
    }
}

#[test]
fn family_drill_and_trend_preserve_scope_and_legacy_aliases() {
    let db = fixture();
    let mut q = query();
    q.client_family = Some("codex".into());
    q.project_id = Some("P".into());
    q.model = Some("m".into());
    let groups_for_family = groups(&db, q.clone(), Some(0), None).unwrap();
    assert_eq!(groups_for_family.len(), 2);
    assert_eq!(
        groups_for_family.iter().filter_map(tokens).sum::<i64>(),
        1160
    );
    q.dimension = UsageDimension::Hour;
    let chart = client_buckets(&db, q.clone()).unwrap();
    assert_eq!(chart.len(), 1);
    assert_eq!(
        (chart[0].client.as_str(), chart[0].tokens),
        ("codex", Some(1160))
    );
    q.client_instance = Some("codex:work".into());
    let chart = client_buckets(&db, q.clone()).unwrap();
    assert_eq!(chart[0].tokens, Some(140));
    let model_chart = model_buckets(&db, q.clone()).unwrap();
    assert_eq!(model_chart[0].tokens, Some(140));
    let performance = session_performance(
        &db,
        serde_json::json!(["work", "session-a"]).to_string(),
        Some(q),
        0,
    )
    .unwrap();
    assert_eq!(performance.records.len(), 1);
    assert_eq!(tokens(&performance.summary.unwrap()), Some(140));
    for (family, instance, expected) in [
        ("antigravity", "antigravity:desktop", 30),
        ("antigravity", "antigravity:cli", 50),
        ("workbuddy", "workbuddy:cn", 7),
        ("workbuddy", "workbuddy:ai", 9),
        ("kimi-code", "kimi-code", 15),
    ] {
        let q = UsageQuery {
            client_family: Some(family.into()),
            client_instance: Some(instance.into()),
            ..query()
        };
        let rows = groups(&db, q, None, None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(tokens(&rows[0]), Some(expected));
    }
    for (legacy, expected) in [
        ("workbuddy", 16),
        ("antigravity", 80),
        ("antigravity:cli", 50),
    ] {
        let q = UsageQuery {
            instance_id: Some(legacy.into()),
            dimension: UsageDimension::Agent,
            ..query()
        };
        let rows = groups(&db, q, None, None).unwrap();
        assert_eq!(rows.iter().filter_map(tokens).sum::<i64>(), expected);
    }
}
