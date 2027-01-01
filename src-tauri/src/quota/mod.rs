mod antigravity;
pub mod claude;
mod codex;
pub mod zcode;
pub use antigravity::Antigravity;
pub use codex::Codex;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;
#[derive(Serialize, Type, Debug, PartialEq)]
pub enum QuotaError {
    AuthorizationRequired,
    ProviderUnavailable,
    Database,
    InvalidAccount,
    InvalidInstance,
    InvalidSnapshot,
    InvalidPlanKey,
    CredentialStore,
}
impl From<rusqlite::Error> for QuotaError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
#[derive(Default, Serialize, Deserialize, Type, Debug)]
pub struct QuotaWindow {
    /// Recorded local charges, never a balance or a utilization ratio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spent_credits: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_group: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_amount: Option<u32>,
    pub used_ratio: Option<f64>,
    #[specta(type=Option<f64>)]
    pub reset_at_ms: Option<i64>,
    #[specta(type=Option<f64>)]
    pub period_ms: Option<i64>,
}
#[derive(Serialize, Type, Debug, PartialEq)]
pub enum QuotaSource {
    Local,
    Official,
}
#[derive(Serialize, Type, Debug)]
pub struct Snapshot {
    pub source: QuotaSource,
    pub windows: Vec<QuotaWindow>,
    #[specta(type=f64)]
    pub fetched_at_ms: i64,
    #[specta(type=Option<f64>)]
    pub expires_at_ms: Option<i64>,
}
#[derive(Serialize, Type, Debug)]
pub enum QuotaStatus {
    Unavailable,
    Expired,
    Available,
}
impl QuotaStatus {
    pub fn at(snapshot: Option<&Snapshot>, now: i64) -> Self {
        match snapshot {
            Some(s) if s.expires_at_ms.is_some_and(|expiry| expiry <= now) => Self::Expired,
            Some(s)
                if s.windows.iter().any(|window| {
                    window.used_ratio.is_some()
                        || window.remaining_amount.is_some()
                        || window.spent_credits.is_some()
                }) =>
            {
                Self::Available
            }
            _ => Self::Unavailable,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Unavailable => "Unavailable",
            Self::Expired => "Expired",
            Self::Available => "Available",
        }
    }
}

#[derive(Serialize, Type)]
pub struct QuotaState {
    pub authorized: bool,
    pub snapshot: Option<Snapshot>,
    pub status: QuotaStatus,
}
pub trait QuotaTransport {
    fn fetch(&self, instance: &str, account: Option<&str>) -> Result<Snapshot, QuotaError>;
}
#[cfg(test)]
pub struct Offline;
#[cfg(test)]
impl QuotaTransport for Offline {
    fn fetch(&self, _: &str, _: Option<&str>) -> Result<Snapshot, QuotaError> {
        Err(QuotaError::ProviderUnavailable)
    }
}
pub fn registered(db: &Connection, id: &str) -> Result<(), QuotaError> {
    // Fixed quota sources do not grant resource privileges.
    if id == crate::agents::antigravity::SOURCE || zcode::Plan::for_id(id).is_some() {
        return Ok(());
    }
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM agents WHERE id=?)",
        [id],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(QuotaError::InvalidInstance);
    }
    Ok(())
}

fn account(a: Option<&str>) -> Result<&str, QuotaError> {
    if a == Some("") {
        return Err(QuotaError::InvalidAccount);
    }
    Ok(a.unwrap_or_default())
}

fn allowed(db: &Connection, id: &str) -> Result<bool, QuotaError> {
    Ok(grant(db, id)?.is_some())
}
// Each authorization replaces the row. A request begun with an old key
// cannot publish its result after revocation followed by a new grant.
fn grant(db: &Connection, id: &str) -> Result<Option<i64>, QuotaError> {
    Ok(db
        .query_row(
            "SELECT rowid FROM quota_authorizations WHERE instance_id=? AND authorized=1",
            [id],
            |r| r.get(0),
        )
        .optional()?)
}
pub fn authorize(db: &Connection, id: &str, value: bool) -> Result<(), QuotaError> {
    db.execute(
        "INSERT OR REPLACE INTO quota_authorizations VALUES(?,?)",
        params![id, value],
    )?;
    Ok(())
}
fn now_ms() -> Result<i64, QuotaError> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| QuotaError::Database)?
        .as_millis() as i64)
}

pub fn get(db: &Connection, id: &str, a: Option<&str>) -> Result<QuotaState, QuotaError> {
    if (id == crate::agents::antigravity::SOURCE || zcode::Plan::for_id(id).is_some())
        && a.is_some()
    {
        return Err(QuotaError::InvalidAccount);
    }
    let snapshot=db.query_row("SELECT source,windows,fetched_at_ms,expires_at_ms FROM quota_snapshots WHERE instance_id=? AND account_id=?",params![id,account(a)?],|r|Ok(Snapshot{source:match r.get::<_,String>(0)?.as_str(){"Local"=>QuotaSource::Local,"Official"=>QuotaSource::Official,_=>return Err(rusqlite::Error::InvalidQuery)},windows:serde_json::from_str(&r.get::<_,String>(1)?).map_err(|_|rusqlite::Error::InvalidQuery)?,fetched_at_ms:r.get(2)?,expires_at_ms:r.get(3)?})).optional()?;
    let now = now_ms()?;
    Ok(QuotaState {
        authorized: allowed(db, id)?,
        status: QuotaStatus::at(snapshot.as_ref(), now),
        snapshot,
    })
}
fn store(db: &Connection, id: &str, a: Option<&str>, s: &Snapshot) -> Result<bool, QuotaError> {
    // The UI renders timestamps as calendar dates.
    const LAST_MS: i64 = 253_402_300_799_999;
    if !(0..=LAST_MS).contains(&s.fetched_at_ms)
        || s.expires_at_ms
            .is_some_and(|t| !(s.fetched_at_ms..=LAST_MS).contains(&t))
        || s.windows.iter().any(|w| {
            w.used_ratio.is_some_and(|v| !v.is_finite() || v < 0.0)
                || w.spent_credits.is_some_and(|v| !v.is_finite() || v < 0.0)
                || w.period_ms.is_some_and(|v| v <= 0)
                || w.reset_at_ms.is_some_and(|t| !(0..=LAST_MS).contains(&t))
        })
    {
        return Err(QuotaError::InvalidSnapshot);
    }
    let source = match s.source {
        QuotaSource::Local => "Local",
        QuotaSource::Official => "Official",
    };
    let windows = serde_json::to_string(&s.windows).map_err(|_| QuotaError::InvalidSnapshot)?;
    let updated = db.execute(
        "INSERT INTO quota_snapshots VALUES(?,?,?,?,?,?)
         ON CONFLICT(instance_id,account_id) DO UPDATE SET source=excluded.source,windows=excluded.windows,
           fetched_at_ms=excluded.fetched_at_ms,expires_at_ms=excluded.expires_at_ms
         WHERE excluded.fetched_at_ms>quota_snapshots.fetched_at_ms
            OR (excluded.fetched_at_ms=quota_snapshots.fetched_at_ms AND excluded.source='Official' AND quota_snapshots.source='Local')",
        params![id, account(a)?, source, windows, s.fetched_at_ms, s.expires_at_ms],
    )?;
    Ok(updated != 0)
}

pub(crate) fn update_local_charges(
    db: &mut Connection,
    id: &str,
    amount: Option<f64>,
) -> Result<bool, QuotaError> {
    let state = get(db, id, None)?;
    let previous = state
        .snapshot
        .as_ref()
        .and_then(|s| s.windows.first())
        .and_then(|w| w.spent_credits);
    if previous == amount && !matches!(state.status, QuotaStatus::Expired) {
        return Ok(false);
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    tx.execute(
        "DELETE FROM quota_snapshots WHERE instance_id=? AND account_id='' AND source='Local'",
        [id],
    )?;
    if let Some(spent) = amount {
        store_local(
            &tx,
            id,
            &Snapshot {
                source: QuotaSource::Local,
                fetched_at_ms: now_ms()?,
                expires_at_ms: None,
                windows: vec![QuotaWindow {
                    spent_credits: Some(spent),
                    ..Default::default()
                }],
            },
        )?;
    }
    tx.commit()?;
    Ok(true)
}

pub(crate) fn expire_local_charges(db: &Connection, id: &str) -> Result<bool, QuotaError> {
    Ok(db.execute(
        "UPDATE quota_snapshots SET expires_at_ms=?2
         WHERE instance_id=?1 AND account_id='' AND source='Local' AND expires_at_ms IS NULL",
        params![id, now_ms()?],
    )? != 0)
}

pub(crate) fn store_local(
    db: &Connection,
    id: &str,
    snapshot: &Snapshot,
) -> Result<bool, QuotaError> {
    store(db, id, None, snapshot)
}

pub fn refresh(
    db: &Connection,
    id: &str,
    a: Option<&str>,
    transport: &impl QuotaTransport,
) -> Result<QuotaState, QuotaError> {
    account(a)?;
    let permission = grant(db, id)?.ok_or(QuotaError::AuthorizationRequired)?;
    let started = now_ms()?;
    let snapshot = match transport.fetch(id, a) {
        Err(
            error @ (QuotaError::ProviderUnavailable
            | QuotaError::InvalidSnapshot
            | QuotaError::InvalidPlanKey
            | QuotaError::CredentialStore),
        ) if id == crate::agents::antigravity::SOURCE || zcode::Plan::for_id(id).is_some() => {
            // Preserve the sample and its observation time. A concurrent successful
            // query must not be invalidated by a slower failed request.
            db.execute(
                "UPDATE quota_snapshots SET expires_at_ms=?2
                 WHERE instance_id=?1 AND account_id='' AND fetched_at_ms<=?2
                 AND expires_at_ms>?2 AND EXISTS(
                    SELECT 1 FROM quota_authorizations WHERE instance_id=?1 AND rowid=?3 AND authorized=1)",
                params![id, started, permission],
            )?;
            return Err(error);
        }
        result => result?,
    };
    if snapshot.source != QuotaSource::Official {
        return Err(QuotaError::InvalidSnapshot);
    }
    // Check revocation and store in one transaction after the provider returns.
    let tx = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
    if grant(&tx, id)? != Some(permission) {
        return Err(QuotaError::AuthorizationRequired);
    }
    store(&tx, id, a, &snapshot)?;
    let state = get(&tx, id, a)?;
    tx.commit()?;
    Ok(state)
}
