use super::*;
use crate::{
    desktop::summary,
    quota::{self, QuotaStatus},
    storage,
};
use serde_json::{Value, json};

fn sample() -> Value {
    json!({
        "status":"SUCCESS", "response":"PRIVATE_SENTINEL", "num_turns":0,
        "command":{"name":"usage","data":{"groups":[
            {"name":"Gemini Models","buckets":[
                {"window":"weekly","remaining_fraction":0.75,"reset_time":"2027-01-01T00:02:00.500Z"},
                {"window":"5h","remaining_fraction":1.0,"reset_time":"1970-01-01T00:00:00Z"}
            ]},
            {"name":"Claude and GPT models","buckets":[
                {"window":"5h","remaining_fraction":0.0},
                {"name":"Requests","remaining_amount":0},
                {"disabled":true}
            ]}
        ]}}
    })
}

#[test]
fn preserves_units_groups_reset_and_no_private_data() {
    let now = 1_798_761_600_000;
    let snapshot = decode(sample().to_string().as_bytes(), now).unwrap();
    let w = &snapshot.windows;
    assert_eq!(w.len(), 4);
    assert_eq!(w[0].model_group.as_deref(), Some("Gemini Models"));
    assert_eq!(w[0].period_ms, Some(604800000));
    assert_eq!(w[0].used_ratio, Some(0.25));
    assert_eq!(w[0].reset_at_ms, Some(now + 120500));
    assert_eq!(snapshot.expires_at_ms, w[0].reset_at_ms);
    assert_eq!(w[1].period_ms, Some(18000000));
    assert_eq!(w[1].used_ratio, Some(0.0));
    assert_eq!(w[1].reset_at_ms, None);
    assert_eq!(w[2].used_ratio, Some(1.0));
    assert_eq!(w[3].remaining_amount, Some(0));
    assert_eq!(w[3].window_label.as_deref(), Some("Requests"));
    assert_eq!(w[3].used_ratio, None);
    assert!(
        !serde_json::to_string(&snapshot)
            .unwrap()
            .contains("PRIVATE_SENTINEL")
    );
}

#[test]
fn rejects_bad_buckets_and_wrong_command_without_partial_quota() {
    for bucket in [
        json!({"remaining_fraction":1.1}),
        json!({"remaining_amount":-1}),
        json!({"remaining_amount":10,"remaining_fraction":0.5}),
        json!({"remaining_fraction":0.5,"reset_time":"tomorrow"}),
        json!({"remaining_fraction":0.5,"reset_time":"1970-01-01T00:00:01Z"}),
        json!({}),
    ] {
        let mut bad = sample();
        bad["command"]["data"]["groups"][1]["buckets"][0] = bucket;
        assert!(matches!(
            decode(bad.to_string().as_bytes(), 2000),
            Err(InvalidSnapshot)
        ));
    }
    let mut bad = sample();
    bad["command"]["name"] = json!("chat");
    assert!(matches!(
        decode(bad.to_string().as_bytes(), 2000),
        Err(InvalidSnapshot)
    ));
    bad["command"]["name"] = json!("usage");
    bad["command"]["data"]["groups"] = json!([]);
    assert!(matches!(
        decode(bad.to_string().as_bytes(), 2000),
        Err(ProviderUnavailable)
    ));
}

#[test]
fn authorization_refresh_offline_failure_revocation_and_summary() {
    struct Fixture;
    impl QuotaTransport for Fixture {
        fn fetch(&self, _: &str, _: Option<&str>) -> Result<Snapshot, QuotaError> {
            let mut data = sample();
            data["command"]["data"]["groups"] =
                json!([{"name":"Model A","buckets":[{"remaining_amount":0,"window":"weekly"}]}]);
            decode(data.to_string().as_bytes(), now_ms()?)
        }
    }
    let db = storage::open(PathBuf::from(":memory:").as_path()).unwrap();
    quota::registered(&db, SOURCE).unwrap();
    assert!(matches!(
        quota::registered(&db, "antigravity:cli"),
        Err(InvalidInstance)
    ));
    assert!(matches!(
        quota::refresh(&db, SOURCE, None, &Fixture),
        Err(AuthorizationRequired)
    ));
    quota::authorize(&db, SOURCE, true).unwrap();
    assert!(matches!(
        quota::refresh(&db, SOURCE, Some("user"), &Antigravity),
        Err(InvalidAccount)
    ));
    let state = quota::refresh(&db, SOURCE, None, &Fixture).unwrap();
    assert!(matches!(state.status, QuotaStatus::Available));
    let snapshot = state.snapshot.unwrap();
    assert_eq!(
        snapshot.expires_at_ms,
        Some(snapshot.fetched_at_ms + 300000)
    );
    let items = serde_json::to_value(summary::quotas(&db).unwrap()).unwrap();
    assert_eq!(items[0]["instance_id"], SOURCE);
    assert_eq!(
        items[0]["state"]["snapshot"]["windows"][0]["remaining_amount"],
        0
    );
    assert!(matches!(
        quota::refresh(&db, SOURCE, None, &Antigravity),
        Err(ProviderUnavailable)
    ));
    let old = quota::get(&db, SOURCE, None).unwrap();
    assert!(matches!(old.status, QuotaStatus::Expired));
    assert_eq!(old.snapshot.unwrap().fetched_at_ms, snapshot.fetched_at_ms);
    quota::authorize(&db, SOURCE, false).unwrap();
    assert!(matches!(
        quota::refresh(&db, SOURCE, None, &Fixture),
        Err(AuthorizationRequired)
    ));
    assert!(!quota::get(&db, SOURCE, None).unwrap().authorized);
}

#[cfg(windows)]
#[test]
fn command_is_fixed_bounded_and_requires_success() {
    let command = |script: &str| {
        let mut cmd = Command::new(
            PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32/WindowsPowerShell/v1.0/powershell.exe"),
        );
        cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
        cmd
    };
    let timeout = Duration::from_secs(10);
    let output = run(command("Write-Output"), timeout).unwrap();
    assert_eq!(
        String::from_utf8(output)
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>(),
        ["usage", "--json"]
    );
    assert!(matches!(
        run(command("exit 9; #"), timeout),
        Err(ProviderUnavailable)
    ));
    assert!(matches!(
        run(
            command("Start-Sleep -Seconds 5; #"),
            Duration::from_millis(100)
        ),
        Err(ProviderUnavailable)
    ));
    assert!(matches!(
        run(command("[Console]::Write(('x' * 1048577)); #"), timeout),
        Err(InvalidSnapshot)
    ));
}
