use super::*;
use resources::write::{self, Change};
#[derive(Serialize, Type, Debug, PartialEq)]
pub enum BatchStatus {
    Succeeded,
    Skipped,
    Failed,
}
#[derive(Serialize, Type, Debug)]
pub enum BatchDetail {
    Operation(String),
    Imported(String),
    Distribution(String),
    Authored,
    Unchanged,
    AlreadyLinked(String),
    WriteError(write::Error),
    LibraryError(LibraryError),
}
#[derive(Serialize, Type, Debug)]
pub struct BatchItemResult {
    target_id: String,
    pub status: BatchStatus,
    detail: BatchDetail,
}
#[derive(Deserialize, Type)]
pub struct ToggleRequest {
    pub binding_id: String,
    pub expected_version: String,
    pub enabled: bool,
}
#[derive(Deserialize, Type)]
pub struct DistributionRequest {
    pub library_item_id: String,
    pub instance_id: String,
    pub scope: Scope,
    pub conflict_mode: ConflictMode,
}

fn result(target_id: String, detail: BatchDetail) -> BatchItemResult {
    use BatchDetail::*;
    let status = match &detail {
        Unchanged
        | AlreadyLinked(_)
        | WriteError(write::Error::Conflict(_))
        | LibraryError(super::LibraryError::Conflict(_) | super::LibraryError::AlreadyExists) => {
            BatchStatus::Skipped
        }
        WriteError(_) | LibraryError(_) => BatchStatus::Failed,
        _ => BatchStatus::Succeeded,
    };
    BatchItemResult {
        target_id,
        status,
        detail,
    }
}
pub fn toggle(db: &mut Connection, items: Vec<ToggleRequest>) -> Vec<BatchItemResult> {
    let mut versions = write::BatchVersions::new();
    items
        .into_iter()
        .map(|r| {
            let outcome = write::apply_in_batch(
                db,
                &r.binding_id,
                &r.expected_version,
                Change::Toggle(r.enabled),
                &mut versions,
            );
            result(
                r.binding_id,
                match outcome {
                    Ok(op) => BatchDetail::Operation(op),
                    Err(e) => BatchDetail::WriteError(e),
                },
            )
        })
        .collect()
}
pub fn authored(db: &Connection, ids: Vec<String>, value: bool) -> Vec<BatchItemResult> {
    const MARK: &str = "INSERT INTO preferences(id,favorite,authored)
    SELECT ?1,0,?2 WHERE EXISTS(SELECT 1 FROM skills WHERE id=?1
    UNION ALL SELECT 1 FROM local_entries WHERE resource=?1 AND data->>'kind'<>'Catalog')
    ON CONFLICT(id) DO UPDATE SET authored=excluded.authored WHERE preferences.authored<>excluded.authored";
    ids.into_iter()
        .map(|id| {
            let detail = match db.execute(MARK, params![id, value]) {
                Ok(1) => BatchDetail::Authored,
                Ok(_) => match db.query_row("SELECT EXISTS(SELECT 1 FROM skills WHERE id=?1 UNION ALL SELECT 1 FROM local_entries WHERE resource=?1 AND data->>'kind'<>'Catalog')",[&id],|r|r.get::<_,bool>(0)){
                    Ok(true)=>BatchDetail::Unchanged,
                    Ok(false)=>BatchDetail::LibraryError(NotFound),
                    Err(_)=>BatchDetail::LibraryError(Database),
                },
                Err(_) => BatchDetail::LibraryError(Database),
            };
            result(id, detail)
        })
        .collect()
}
pub fn import(db: &mut Connection, ids: Vec<String>) -> Vec<BatchItemResult> {
    ids.into_iter()
        .map(|id| {
            let outcome = mutate(db, |tx| import_native(tx, &id));
            result(
                id,
                match outcome {
                    Ok(i) => BatchDetail::Imported(i.id),
                    Err(e) => BatchDetail::LibraryError(e),
                },
            )
        })
        .collect()
}
pub fn distribute_many(
    db: &mut Connection,
    items: Vec<DistributionRequest>,
) -> Vec<BatchItemResult> {
    items
        .into_iter()
        .map(|r| {
            let outcome = mutate(db, |tx| {
                distribute(
                    tx,
                    &r.library_item_id,
                    &r.instance_id,
                    r.scope,
                    r.conflict_mode,
                )
            });
            result(
                r.library_item_id,
                match outcome {
                    Ok(LinkResult::Linked(id)) => BatchDetail::Distribution(id),
                    Ok(LinkResult::AlreadyLinked(id)) => BatchDetail::AlreadyLinked(id),
                    Err(e) => BatchDetail::LibraryError(e),
                },
            )
        })
        .collect()
}
