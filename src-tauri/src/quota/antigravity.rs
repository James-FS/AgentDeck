//! agy usage is a non-interactive account query. The CLI owns the sign-in.
use super::{
    QuotaError::{self, *},
    QuotaSource, QuotaTransport, QuotaWindow, Snapshot, now_ms,
};
use crate::agents::{antigravity::SOURCE, usage::time};
use serde::Deserialize;
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

pub struct Antigravity;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
struct Output {
    status: String,
    command: UsageCommand,
}
#[derive(Deserialize)]
struct UsageCommand {
    name: String,
    data: Data,
}
#[derive(Deserialize)]
struct Data {
    groups: Vec<Group>,
}
#[derive(Deserialize)]
struct Group {
    name: String,
    buckets: Vec<Bucket>,
}
#[derive(Deserialize)]
struct Bucket {
    window: Option<String>,
    name: Option<String>,
    disabled: Option<bool>,
    remaining_fraction: Option<f64>,
    remaining_amount: Option<u32>,
    reset_time: Option<String>,
}

fn label(value: &str) -> Result<String, QuotaError> {
    let text = value.trim();
    if text.is_empty() || text.len() > 128 || text.chars().any(char::is_control) {
        return Err(InvalidSnapshot);
    }
    Ok(text.to_owned())
}

fn decode(bytes: &[u8], now: i64) -> Result<Snapshot, QuotaError> {
    let output: Output = serde_json::from_slice(bytes).map_err(|_| InvalidSnapshot)?;
    if output.status != "SUCCESS" || output.command.name != "usage" {
        return Err(InvalidSnapshot);
    }
    let mut windows = Vec::new();
    // Freshness is separate from the service's reset schedule. It never
    // triggers polling; refresh requires an authorized view or user action.
    let mut expires = now + 5 * 60_000;
    for group in output.command.data.groups {
        let name = label(&group.name)?;
        for bucket in group.buckets {
            if bucket.disabled == Some(true) {
                continue;
            }
            let used_ratio = match (bucket.remaining_fraction, bucket.remaining_amount) {
                (Some(v), None) if (0.0..=1.0).contains(&v) => Some(1.0 - v),
                (None, Some(_)) => None,
                _ => return Err(InvalidSnapshot),
            };
            let reset_at_ms = match bucket.reset_time {
                None => None,
                Some(stamp) => {
                    let reset = time(&serde_json::Value::String(stamp)).ok_or(InvalidSnapshot)?;
                    // An unused bucket can carry the Unix epoch before the first reset.
                    if reset == 0 {
                        None
                    } else {
                        if reset <= now {
                            return Err(InvalidSnapshot);
                        }
                        expires = expires.min(reset);
                        Some(reset)
                    }
                }
            };
            let (period_ms, window_label) = match bucket.window.as_deref() {
                Some("weekly") => (Some(7 * 86_400_000), None),
                Some("5h") => (Some(5 * 3_600_000), None),
                other => (
                    None,
                    other.or(bucket.name.as_deref()).map(label).transpose()?,
                ),
            };
            windows.push(QuotaWindow {
                spent_credits: None,
                model_group: Some(name.clone()),
                window_label,
                remaining_amount: bucket.remaining_amount,
                used_ratio,
                reset_at_ms,
                period_ms,
            });
        }
    }
    if windows.is_empty() {
        return Err(ProviderUnavailable);
    }
    Ok(Snapshot {
        source: QuotaSource::Official,
        windows,
        fetched_at_ms: now,
        expires_at_ms: Some(expires),
    })
}

fn run(mut command: Command, timeout: Duration) -> Result<Vec<u8>, QuotaError> {
    const LIMIT: u64 = 1024 * 1024;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .args(["usage", "--json"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| ProviderUnavailable)?;
    let output = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::sync_channel(1);
    let deadline = Instant::now() + timeout;
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = output
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map(|_| bytes);
        // A timed-out caller has already closed the receiver.
        drop(tx.send(result));
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(ProviderUnavailable),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            _ => {
                child
                    .kill()
                    .and_then(|_| child.wait())
                    .map_err(|_| ProviderUnavailable)?;
                return Err(ProviderUnavailable);
            }
        }
    }
    let bytes = rx
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| ProviderUnavailable)?
        .map_err(|_| ProviderUnavailable)?;
    if bytes.len() as u64 > LIMIT {
        return Err(InvalidSnapshot);
    }
    Ok(bytes)
}

impl QuotaTransport for Antigravity {
    fn fetch(&self, id: &str, account: Option<&str>) -> Result<Snapshot, QuotaError> {
        if id != SOURCE {
            return Err(InvalidInstance);
        }
        if account.is_some() {
            return Err(InvalidAccount);
        }
        if cfg!(test) || crate::desktop::isolated() {
            return Err(ProviderUnavailable);
        }
        // Only use Google's Windows installation path. Never resolve a command
        // from a project, an imported directory or the process search path.
        let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(ProviderUnavailable)?)
            .join("agy")
            .join("bin");
        let exe = dir.join("agy.exe");
        crate::backup::check(&exe).map_err(|_| ProviderUnavailable)?;
        let mut command = Command::new(exe);
        command.current_dir(dir);
        let bytes = run(command, Duration::from_secs(15))?;
        decode(&bytes, now_ms()?)
    }
}
