use super::*;
use crate::quota;
use serde_json::json;

#[test]
fn limits_are_used_percentages_and_keep_provider_periods() {
    let data = json!({"success":true,"data":{"limits":[
        {"type":"TOKENS_LIMIT","unit":3,"number":5,"percentage":25,"nextResetTime":120000},
        {"type":"CREDIT_LIMIT","unit":6,"number":1,"percentage":0},
        {"type":"TIME_LIMIT","unit":5,"number":1,"percentage":100},
        {"type":"OTHER","percentage":12}
    ]},"msg":"PRIVATE_SENTINEL"});
    let snapshot = decode(data.to_string().as_bytes(), 1000).unwrap();
    assert_eq!(snapshot.windows.len(), 3);
    let w = &snapshot.windows;
    assert_eq!(
        (w[0].period_ms, w[0].used_ratio, w[0].reset_at_ms),
        (Some(18_000_000), Some(0.25), Some(120000))
    );
    assert_eq!(snapshot.expires_at_ms, Some(120000));
    assert_eq!(
        (w[1].period_ms, w[1].used_ratio),
        (Some(604800000), Some(0.))
    );
    assert_eq!(w[2].model_group.as_deref(), Some("MCP"));
    assert_eq!((w[2].period_ms, w[2].used_ratio), (None, Some(1.)));
    assert!(
        !serde_json::to_string(&snapshot)
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
}

#[test]
fn malformed_quota_or_key_cannot_become_success() {
    for bad in ["", "bad key", "x\r\nX-Test: 1", "key\0x"] {
        assert!(matches!(validate_key(bad), Err(InvalidPlanKey)))
    }
    for bucket in [
        json!({"type":"TOKENS_LIMIT","unit":6,"percentage":101}),
        json!({"type":"TOKENS_LIMIT","unit":6,"percentage":null}),
        json!({"type":"CREDIT_LIMIT","unit":3,"number":5,"percentage":0,"nextResetTime":1}),
    ] {
        let v = json!({"success":true,"data":{"limits":[bucket]}});
        assert!(matches!(
            decode(v.to_string().as_bytes(), 2000),
            Err(InvalidSnapshot)
        ));
    }
    assert!(matches!(
        decode(br#"{"success":false}"#, 0),
        Err(ProviderUnavailable)
    ));
    assert!(matches!(
        decode(br#"{"success":true,"data":{"limits":[]}}"#, 0),
        Err(ProviderUnavailable)
    ));
}

#[test]
fn replacing_the_key_during_refresh_does_not_publish_previous_account_data() {
    struct Replace<'a>(&'a Connection);
    impl QuotaTransport for Replace<'_> {
        fn fetch(&self, id: &str, _: Option<&str>) -> Result<Snapshot, QuotaError> {
            quota::authorize(self.0, id, false)?;
            quota::authorize(self.0, id, true)?;
            decode(br#"{"success":true,"data":{"limits":[{"type":"TOKENS_LIMIT","unit":6,"percentage":1}]}}"#,now_ms()?)
        }
    }
    let db = crate::storage::open(std::path::Path::new(":memory:")).unwrap();
    quota::authorize(&db, BIGMODEL, true).unwrap();
    assert!(matches!(
        quota::refresh(&db, BIGMODEL, None, &Replace(&db)),
        Err(AuthorizationRequired)
    ));
    assert!(quota::get(&db, BIGMODEL, None).unwrap().snapshot.is_none());
}

#[test]
fn plans_and_permissions_are_separate_and_tests_never_open_real_vault() {
    let db = crate::storage::open(std::path::Path::new(":memory:")).unwrap();
    let cn = Plan::for_id(BIGMODEL).unwrap();
    let global = Plan::for_id(ZAI).unwrap();
    assert_eq!(cn.host, "open.bigmodel.cn");
    assert_eq!(global.host, "api.z.ai");
    assert!(Plan::for_id("https://example.invalid").is_none());
    assert!(matches!(
        cn.set_authorization(&db, true, None),
        Err(CredentialStore)
    ));
    assert!(matches!(
        quota::refresh(&db, BIGMODEL, None, &cn),
        Err(AuthorizationRequired)
    ));
    quota::authorize(&db, BIGMODEL, true).unwrap();
    assert!(matches!(
        quota::refresh(&db, BIGMODEL, None, &cn),
        Err(ProviderUnavailable)
    ));
    assert!(matches!(
        quota::refresh(&db, ZAI, None, &global),
        Err(AuthorizationRequired)
    ));
    assert!(matches!(
        quota::refresh(&db, BIGMODEL, None, &global),
        Err(InvalidInstance)
    ));
    assert!(matches!(
        quota::get(&db, BIGMODEL, Some("foreign")),
        Err(InvalidAccount)
    ));
    let summary = serde_json::to_value(crate::desktop::summary::quotas(&db).unwrap()).unwrap();
    assert_eq!(summary.as_array().unwrap().len(), 1);
    assert_eq!(summary[0]["instance_id"], BIGMODEL);
}
