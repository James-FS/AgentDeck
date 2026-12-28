pub mod claude;
mod codex;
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
}
impl From<rusqlite::Error> for QuotaError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database
    }
}
#[derive(Serialize, Deserialize, Type, Debug)]
pub struct QuotaWindow {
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
            Some(s) if s.windows.iter().any(|window| window.used_ratio.is_some()) => {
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
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM quota_authorizations WHERE instance_id=? AND authorized=1)",
        [id],
        |r| r.get(0),
    )?)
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
    if !allowed(db, id)? {
        return Err(QuotaError::AuthorizationRequired);
    }
    let snapshot = transport.fetch(id, a)?;
    if snapshot.source != QuotaSource::Official {
        return Err(QuotaError::InvalidSnapshot);
    }
    // Check revocation and store in one transaction after the provider returns.
    let tx = rusqlite::Transaction::new_unchecked(db, rusqlite::TransactionBehavior::Immediate)?;
    if !allowed(&tx, id)? {
        return Err(QuotaError::AuthorizationRequired);
    }
    store(&tx, id, a, &snapshot)?;
    let state = get(&tx, id, a)?;
    tx.commit()?;
    Ok(state)
}
