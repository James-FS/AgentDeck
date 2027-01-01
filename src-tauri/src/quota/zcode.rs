//! Personal Coding Plan, as documented by zai-org/ZCode. Each fixed host has
//! its own authorization and Windows generic credential. No ZCode login files.
use super::{
    QuotaError::{self, *},
    QuotaSource, QuotaTransport, QuotaWindow, Snapshot, now_ms,
};
use rusqlite::Connection;
use serde::Deserialize;

pub const BIGMODEL: &str = "zcode:bigmodel";
pub const ZAI: &str = "zcode:zai";

#[cfg(test)]
mod tests;

pub struct Plan {
    id: &'static str,
    host: &'static str,
}

impl Plan {
    pub fn for_id(id: &str) -> Option<Self> {
        match id {
            BIGMODEL => Some(Self {
                id: BIGMODEL,
                host: "open.bigmodel.cn",
            }),
            ZAI => Some(Self {
                id: ZAI,
                host: "api.z.ai",
            }),
            _ => None,
        }
    }

    pub fn set_authorization(
        &self,
        db: &Connection,
        enabled: bool,
        key: Option<String>,
    ) -> Result<(), QuotaError> {
        if cfg!(test) || crate::desktop::isolated() {
            return Err(CredentialStore);
        }
        #[cfg(windows)]
        {
            // Never show a prior key's quota after the account changes.
            let tx =
                rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
            super::authorize(&tx, self.id, enabled)?;
            tx.execute("DELETE FROM quota_snapshots WHERE instance_id=?", [self.id])?;
            if enabled {
                let key = key.ok_or(InvalidPlanKey)?;
                validate_key(&key)?;
                vault::store(self.host, key)?;
            }
            tx.commit()?;
            if !enabled {
                vault::remove(self.host)?;
            }
            Ok(())
        }
        #[cfg(not(windows))]
        Err(CredentialStore)
    }
}

fn validate_key(key: &str) -> Result<(), QuotaError> {
    if key.is_empty() || key.len() > 1024 || !key.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(InvalidPlanKey);
    }
    Ok(())
}

impl QuotaTransport for Plan {
    fn fetch(&self, id: &str, account: Option<&str>) -> Result<Snapshot, QuotaError> {
        if id != self.id {
            return Err(InvalidInstance);
        }
        if account.is_some() {
            return Err(InvalidAccount);
        }
        if cfg!(test) || crate::desktop::isolated() {
            return Err(ProviderUnavailable);
        }
        #[cfg(windows)]
        {
            use crate::https::{Client, Error};
            let key = vault::read(self.host)?;
            validate_key(&key)?;
            let client = Client::new(self.host).map_err(|_| ProviderUnavailable)?;
            let body = client
                .get(
                    "/api/monitor/usage/quota/limit",
                    &format!("Authorization: {key}\r\n"),
                    1024 * 1024,
                )
                .map_err(|e| match e {
                    Error::Request(401 | 403) => InvalidPlanKey,
                    Error::Limit => InvalidSnapshot,
                    Error::Request(_) => ProviderUnavailable,
                })?;
            decode(&body, now_ms()?)
        }
        #[cfg(not(windows))]
        Err(ProviderUnavailable)
    }
}

#[derive(Deserialize)]
struct Response {
    success: bool,
    data: Option<Limits>,
}
#[derive(Deserialize)]
struct Limits {
    limits: Vec<Limit>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limit {
    #[serde(rename = "type")]
    kind: String,
    unit: Option<u32>,
    number: Option<u32>,
    percentage: Option<f64>,
    next_reset_time: Option<i64>,
}

fn decode(bytes: &[u8], now: i64) -> Result<Snapshot, QuotaError> {
    let response: Response = serde_json::from_slice(bytes).map_err(|_| InvalidSnapshot)?;
    if !response.success {
        return Err(ProviderUnavailable);
    }
    let mut windows = vec![];
    let mut expires = now + 300_000;
    for limit in response.data.ok_or(InvalidSnapshot)?.limits {
        let group = match limit.kind.as_str() {
            "TOKENS_LIMIT" => "Tokens",
            "CREDIT_LIMIT" => "Credits",
            "TIME_LIMIT" => "MCP",
            _ => continue,
        };
        let period_ms = match (group, limit.unit, limit.number) {
            ("MCP", Some(5), Some(1)) => None,
            ("Tokens" | "Credits", Some(3), Some(5)) => Some(18_000_000),
            ("Tokens" | "Credits", Some(6), _) => Some(604_800_000),
            _ => continue,
        };
        let used = limit
            .percentage
            .filter(|v| (0.0..=100.0).contains(v))
            .ok_or(InvalidSnapshot)?;
        if let Some(reset) = limit.next_reset_time {
            if reset <= now {
                return Err(InvalidSnapshot);
            }
            expires = expires.min(reset)
        }
        windows.push(QuotaWindow {
            spent_credits: None,
            model_group: Some(group.into()),
            window_label: None,
            remaining_amount: None,
            used_ratio: Some(used / 100.),
            period_ms,
            reset_at_ms: limit.next_reset_time,
        });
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

#[cfg(windows)]
mod vault {
    use super::{CredentialStore, QuotaError};
    use windows_sys::Win32::{Foundation::ERROR_NOT_FOUND, Security::Credentials::*};

    fn target(host: &str) -> Vec<u16> {
        format!("AgentDeck/ZCode/{host}")
            .encode_utf16()
            .chain([0])
            .collect()
    }
    pub(super) fn store(host: &str, key: String) -> Result<(), QuotaError> {
        let mut name = target(host);
        let mut bytes = key.into_bytes();
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: name.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            CredentialBlobSize: bytes.len() as u32,
            CredentialBlob: bytes.as_mut_ptr(),
            ..Default::default()
        };
        // Both owned buffers stay alive through the synchronous copy.
        let ok = unsafe { CredWriteW(&credential, 0) };
        bytes.fill(0);
        if ok == 0 {
            return Err(CredentialStore);
        }
        Ok(())
    }
    pub(super) fn read(host: &str) -> Result<String, QuotaError> {
        let mut ptr = std::ptr::null_mut();
        // CredReadW owns one allocation including the blob, freed after copying.
        unsafe {
            if CredReadW(target(host).as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
                return Err(CredentialStore);
            }
            let c = &*ptr;
            let bytes = if c.CredentialBlobSize == 0 {
                vec![]
            } else {
                std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
            };
            CredFree(ptr.cast());
            String::from_utf8(bytes).map_err(|_| CredentialStore)
        }
    }
    pub(super) fn remove(host: &str) -> Result<(), QuotaError> {
        // Only our fixed per-provider target is eligible for revocation.
        if unsafe { CredDeleteW(target(host).as_ptr(), CRED_TYPE_GENERIC, 0) } == 0
            && std::io::Error::last_os_error().raw_os_error() != Some(ERROR_NOT_FOUND as i32)
        {
            return Err(CredentialStore);
        }
        Ok(())
    }
}
