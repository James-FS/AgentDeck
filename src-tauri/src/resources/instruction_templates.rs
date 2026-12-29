use super::{IndexError, digest};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use specta::Type;

type Result<T> = std::result::Result<T, IndexError>;
const MAX_BODY: usize = 256 * 1024;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, Type)]
pub enum InstructionTemplateCategory {
    General,
    Language,
    Project,
}

#[derive(Clone, Debug, Deserialize, Serialize, Type)]
pub struct InstructionTemplateDraft {
    pub title: String,
    pub category: InstructionTemplateCategory,
    pub body: String,
}

#[derive(Debug, Serialize, Type)]
pub struct InstructionTemplateSummary {
    pub id: String,
    pub title: String,
    pub category: InstructionTemplateCategory,
    pub version: String,
}

#[derive(Debug, Serialize, Type)]
pub struct InstructionTemplate {
    pub summary: InstructionTemplateSummary,
    pub body: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, Type)]
pub struct TemplateVersion {
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, Type)]
pub struct TemplateApplication {
    pub parts: Vec<TemplateVersion>,
    pub linked: bool,
}

#[derive(Debug, Serialize, Type)]
pub struct TemplateComposition {
    pub parts: Vec<TemplateVersion>,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Type)]
pub enum TemplateTrackingState {
    Current,
    UpdateAvailable,
    TargetChanged,
    MergeRequired,
}

#[derive(Debug, Serialize, Type)]
pub struct TemplateTracking {
    pub parts: Vec<TemplateVersion>,
    pub state: TemplateTrackingState,
}

fn summary(row: &rusqlite::Row<'_>) -> Result<InstructionTemplateSummary> {
    Ok(InstructionTemplateSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        category: serde_json::from_str(&row.get::<_, String>(2)?)?,
        version: row.get(3)?,
    })
}

pub fn list(db: &Connection) -> Result<Vec<InstructionTemplateSummary>> {
    let mut statement = db.prepare(
        "SELECT id,title,category,version FROM instruction_templates ORDER BY category,title,id",
    )?;
    let mut rows = statement.query([])?;
    let mut templates = Vec::new();
    while let Some(row) = rows.next()? {
        templates.push(summary(row)?);
    }
    Ok(templates)
}

pub fn get(db: &Connection, id: &str) -> Result<InstructionTemplate> {
    let mut stmt =
        db.prepare("SELECT id,title,category,version,body FROM instruction_templates WHERE id=?")?;
    let mut rows = stmt.query([id])?;
    let row = rows.next()?.ok_or(IndexError::NotFound)?;
    Ok(InstructionTemplate {
        summary: summary(row)?,
        body: row.get(4)?,
    })
}

pub fn save(
    db: &mut Connection,
    existing: Option<&TemplateVersion>,
    draft: &InstructionTemplateDraft,
) -> Result<InstructionTemplateSummary> {
    let title = draft.title.trim();
    if title.is_empty()
        || title.len() > 256
        || title.contains(['\r', '\n'])
        || draft.body.trim().is_empty()
        || draft.body.len() > MAX_BODY
    {
        return Err(IndexError::InvalidConfig);
    }
    let category = serde_json::to_string(&draft.category)?;
    let version = digest(&serde_json::to_vec(&(title, &draft.category, &draft.body))?);
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let id = if let Some(existing) = existing {
        if tx.execute(
            "UPDATE instruction_templates SET title=?1,category=?2,body=?3,version=?4 WHERE id=?5 AND version=?6",
            params![title, category, draft.body, version, existing.id, existing.version],
        )? != 1 {
            return Err(IndexError::DocumentChanged);
        }
        existing.id.clone()
    } else {
        tx.query_row(
            "INSERT INTO instruction_templates VALUES(lower(hex(randomblob(16))),?,?,?,?) RETURNING id",
            params![title, category, draft.body, version], |row| row.get(0),
        )?
    };
    tx.commit()?;
    Ok(InstructionTemplateSummary {
        id,
        title: title.into(),
        category: draft.category.clone(),
        version,
    })
}

pub fn compose(db: &Connection, ids: &[String]) -> Result<TemplateComposition> {
    if ids.is_empty() || ids.len() > 16 {
        return Err(IndexError::InvalidConfig);
    }
    let tx = db.unchecked_transaction()?;
    let mut parts = Vec::new();
    let mut fragments = Vec::new();
    for id in ids {
        let template = get(&tx, id)?;
        parts.push(TemplateVersion {
            id: template.summary.id,
            version: template.summary.version,
        });
        fragments.push(template.body.trim().to_owned());
    }
    tx.commit()?;
    Ok(TemplateComposition {
        parts,
        text: fragments.join("\n\n"),
    })
}

pub(super) fn validate(db: &Connection, selection: &TemplateApplication) -> Result<()> {
    if selection.parts.is_empty() || selection.parts.len() > 16 {
        return Err(IndexError::InvalidConfig);
    }
    for part in &selection.parts {
        let version: Option<String> = db
            .query_row(
                "SELECT version FROM instruction_templates WHERE id=?",
                [&part.id],
                |row| row.get(0),
            )
            .optional()?;
        if version.as_deref() != Some(part.version.as_str()) {
            return Err(IndexError::DocumentChanged);
        }
    }
    Ok(())
}

pub(super) fn record(
    db: &Connection,
    id: &str,
    selection: &TemplateApplication,
    target_version: &str,
) -> Result<()> {
    db.execute(
        "INSERT INTO document_templates VALUES(?,?,?)
         ON CONFLICT(document_id) DO UPDATE SET fragments=excluded.fragments,target_version=excluded.target_version",
        params![id, serde_json::to_string(&selection.parts)?, target_version],
    )?;
    Ok(())
}

pub(super) fn tracking(
    db: &Connection,
    id: &str,
    version: &str,
) -> Result<Option<TemplateTracking>> {
    let applied: Option<(String, String)> = db
        .query_row(
            "SELECT fragments,target_version FROM document_templates WHERE document_id=?",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((fragments, target_version)) = applied else {
        return Ok(None);
    };
    let parts: Vec<TemplateVersion> = serde_json::from_str(&fragments)?;
    let updated = match validate(
        db,
        &TemplateApplication {
            parts: parts.clone(),
            linked: true,
        },
    ) {
        Ok(()) => false,
        Err(IndexError::DocumentChanged) => true,
        Err(error) => return Err(error),
    };
    let state = match (updated, version != target_version) {
        (false, false) => TemplateTrackingState::Current,
        (true, false) => TemplateTrackingState::UpdateAvailable,
        (false, true) => TemplateTrackingState::TargetChanged,
        (true, true) => TemplateTrackingState::MergeRequired,
    };
    Ok(Some(TemplateTracking { parts, state }))
}

pub fn unlink(db: &Connection, project_id: &str, id: &str) -> Result<()> {
    let project = super::documents::project(db, project_id)?;
    if db.execute(
        "DELETE FROM document_templates WHERE document_id=? AND EXISTS(SELECT 1 FROM project_documents WHERE id=?1 AND project_root=?2)",
        params![id, project.root()],
    )? != 1 { return Err(IndexError::NotFound); }
    Ok(())
}

#[cfg(test)]
#[test]
fn compose_order_and_tracking_follow_template_and_target_versions() {
    use super::{documents, inventory};
    let temp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = inventory::register_project(&db, temp.path()).unwrap();
    let path = temp.path().join("AGENTS.md");
    std::fs::write(&path, "# fixture").unwrap();
    let picked = documents::select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = documents::bind(
        &mut db,
        &project.id,
        &picked,
        &[documents::DocumentProperties {
            alias: String::new(),
            category: documents::DocumentCategory::Instructions,
            pinned: false,
            position: 0,
        }],
    )
    .unwrap()
    .remove(0);
    let mut first = InstructionTemplateDraft {
        title: "First".into(),
        category: InstructionTemplateCategory::General,
        body: "first".into(),
    };
    let second = InstructionTemplateDraft {
        title: "Second".into(),
        category: InstructionTemplateCategory::Project,
        body: "second".into(),
    };
    let a = save(&mut db, None, &first).unwrap();
    let b = save(&mut db, None, &second).unwrap();
    let composition = compose(&db, &[b.id, a.id.clone()]).unwrap();
    assert_eq!(composition.text, "second\n\nfirst");
    let selection = TemplateApplication {
        parts: composition.parts.clone(),
        linked: true,
    };
    let version = documents::read(&db, &project.id, &id).unwrap().version;
    validate(&db, &selection).unwrap();
    record(&db, &id, &selection, &version).unwrap();
    assert_eq!(
        tracking(&db, &id, &version).unwrap().unwrap().state,
        TemplateTrackingState::Current
    );
    first.body = "updated".into();
    save(&mut db, Some(&composition.parts[1]), &first).unwrap();
    assert!(matches!(
        validate(&db, &selection),
        Err(IndexError::DocumentChanged)
    ));
    assert_eq!(
        tracking(&db, &id, &version).unwrap().unwrap().state,
        TemplateTrackingState::UpdateAvailable
    );
    assert_eq!(
        tracking(&db, &id, "different").unwrap().unwrap().state,
        TemplateTrackingState::MergeRequired
    );
    unlink(&db, &project.id, &id).unwrap();
    assert!(tracking(&db, &id, &version).unwrap().is_none());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "# fixture");
}
