//! Explicitly configured Codex App Server. The CLI owns authentication.
use super::{
    QuotaError::{self, *},
    QuotaSource, QuotaTransport, QuotaWindow, Snapshot, allowed,
};
use crate::resources::Client;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{Receiver, sync_channel},
    time::{Duration, Instant},
};

pub struct Codex<'a>(pub &'a rusqlite::Connection);

fn decode(result: &Value, now: i64) -> Result<Snapshot, QuotaError> {
    let limits = match result.get("rateLimitsByLimitId") {
        Some(map) if !map.is_null() => &map["codex"],
        _ => &result["rateLimits"],
    };
    if limits["limitId"] != "codex" {
        return Err(ProviderUnavailable);
    }
    let mut windows = Vec::new();
    for key in ["primary", "secondary"] {
        let w = &limits[key];
        if w.is_null() {
            continue;
        }
        let used = w["usedPercent"]
            .as_f64()
            .filter(|v| (0.0..=100.0).contains(v))
            .ok_or(InvalidSnapshot)?;
        let period = w["windowDurationMins"]
            .as_i64()
            .filter(|n| *n > 0)
            .and_then(|v| v.checked_mul(60_000))
            .ok_or(InvalidSnapshot)?;
        let reset = w["resetsAt"]
            .as_i64()
            .and_then(|v| v.checked_mul(1000))
            .filter(|t| *t > now)
            .ok_or(InvalidSnapshot)?;
        windows.push(QuotaWindow {
            used_ratio: Some(used / 100.),
            period_ms: Some(period),
            reset_at_ms: Some(reset),
            ..Default::default()
        });
    }
    let expiry = windows
        .iter()
        .filter_map(|w| w.reset_at_ms)
        .min()
        .ok_or(ProviderUnavailable)?;
    Ok(Snapshot {
        source: QuotaSource::Official,
        windows,
        fetched_at_ms: now,
        expires_at_ms: Some(expiry),
    })
}

fn reply(rx: &Receiver<Value>, id: u64, until: Instant) -> Result<Value, QuotaError> {
    loop {
        let mut message = rx
            .recv_timeout(until.saturating_duration_since(Instant::now()))
            .map_err(|_| ProviderUnavailable)?;
        if message.get("id").is_none() && message["method"].is_string() {
            continue;
        }
        if message["id"] != id || !message["result"].is_object() || message.get("error").is_some() {
            return Err(ProviderUnavailable);
        }
        return Ok(message["result"].take());
    }
}

fn exchange(
    mut input: impl Write,
    rx: Receiver<Value>,
    authorized: impl FnOnce() -> Result<bool, QuotaError>,
) -> Result<Value, QuotaError> {
    let until = Instant::now() + Duration::from_secs(15);
    let mut send = |request: Value| writeln!(input, "{request}").map_err(|_| ProviderUnavailable);
    send(
        json!({"method":"initialize","id":1,"params":{"clientInfo":{"name":"agentdeck","title":"AgentDeck","version":env!("CARGO_PKG_VERSION")}}}),
    )?;
    reply(&rx, 1, until)?;
    send(json!({"method":"initialized"}))?;
    if !authorized()? {
        return Err(AuthorizationRequired);
    }
    send(json!({"method":"account/rateLimits/read","id":2}))?;
    reply(&rx, 2, until)
}

impl QuotaTransport for Codex<'_> {
    fn fetch(&self, id: &str, account: Option<&str>) -> Result<Snapshot, QuotaError> {
        if account.is_some() {
            return Err(InvalidAccount);
        }
        if cfg!(debug_assertions) && std::env::var_os("AGENTDECK_TEST_ROOT").is_some() {
            return Err(ProviderUnavailable);
        }
        let agent = crate::resources::agents(self.0)
            .map_err(|_| Database)?
            .into_iter()
            .find(|a| a.id == id)
            .ok_or(InvalidInstance)?;
        if agent.client != Client::Codex {
            return Err(ProviderUnavailable);
        }
        let path = std::env::var_os("AGENTDECK_CODEX_EXE").ok_or(ProviderUnavailable)?;
        let exe = Path::new(&path);
        crate::backup::check(exe).map_err(|_| ProviderUnavailable)?;
        crate::backup::check(Path::new(&agent.root)).map_err(|_| InvalidInstance)?;
        if !exe
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("codex.exe"))
        {
            return Err(ProviderUnavailable);
        }
        let mut command = Command::new(exe);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let mut child = command
            .arg("app-server")
            .env("CODEX_HOME", &agent.root)
            .current_dir(&agent.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| ProviderUnavailable)?;
        let output = child.stdout.take().unwrap();
        let (tx, rx) = sync_channel(1);
        // Bound the entire exchange, including notifications. Never retain CLI output on disk.
        std::thread::spawn(move || {
            for line in BufReader::new(output.take(1024 * 1024)).split(b'\n') {
                let Ok(bytes) = line else { break };
                let Ok(message) = serde_json::from_slice(&bytes) else {
                    break;
                };
                if tx.send(message).is_err() {
                    break;
                }
            }
        });
        let result = exchange(child.stdin.take().unwrap(), rx, || allowed(self.0, id));
        if child.try_wait().map_err(|_| ProviderUnavailable)?.is_none() {
            child.kill().map_err(|_| ProviderUnavailable)?;
        }
        child.wait().map_err(|_| ProviderUnavailable)?;
        decode(&result?, super::now_ms()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_windows_use_codex_only() {
        let mut result = json!({"rateLimitsByLimitId":{"codex":{"limitId":"codex","primary":{"usedPercent":25,"windowDurationMins":300,"resetsAt":99},"secondary":{"usedPercent":0,"windowDurationMins":10080,"resetsAt":88}}},"credits":{"balance":"NEVER_STORE"}});
        let s = decode(&result, 100).unwrap();
        assert_eq!(s.windows.len(), 2);
        assert_eq!(s.windows[0].used_ratio, Some(0.25));
        assert_eq!(s.windows[0].period_ms, Some(18_000_000));
        assert_eq!(s.expires_at_ms, Some(88000));
        assert!(!serde_json::to_string(&s).unwrap().contains("NEVER_STORE"));
        assert_eq!(decode(&result, 88000).unwrap_err(), InvalidSnapshot);
        result["rateLimitsByLimitId"]["codex"]["primary"]["usedPercent"] = json!(101);
        assert_eq!(decode(&result, 1).unwrap_err(), InvalidSnapshot);
        assert_eq!(
            decode(&json!({"rateLimits":{"limitId":"other"}}), 1).unwrap_err(),
            ProviderUnavailable
        );
    }
    #[test]
    fn rpc_checks_permission_after_handshake() {
        for permit in [false, true] {
            let (tx, rx) = sync_channel(3);
            tx.send(json!({"id":1,"result":{}})).unwrap();
            tx.send(json!({"method":"account/updated"})).unwrap();
            tx.send(json!({"id":2,"result":{"ok":true}})).unwrap();
            let mut wire = Vec::new();
            let response = exchange(&mut wire, rx, || Ok(permit));
            assert_eq!(
                String::from_utf8(wire)
                    .unwrap()
                    .contains("account/rateLimits/read"),
                permit
            );
            if permit {
                assert_eq!(response.unwrap()["ok"], true)
            } else {
                assert_eq!(response.unwrap_err(), AuthorizationRequired)
            }
        }
    }
}
