use super::DesktopError;
use crate::{
    library, quota, resources,
    usage::{self, UsageDimension, UsageGroup, UsageQuery},
};
use rusqlite::Connection;
use serde::Serialize;
use specta::Type;

#[derive(Serialize, Type, Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum TargetKind {
    SkillResource,
    EntryBinding,
    Client,
    Project,
    LibraryItem,
    Distribution,
    System,
}
#[derive(Serialize, Type, Debug)]
pub enum AttentionReason {
    Missing,
    Invalid,
    SourceMissing,
    BrokenLink,
    TargetDrift,
    InvalidReference,
    WatcherError,
    RefreshError,
}
#[derive(Serialize, Type, Debug)]
pub struct SearchHit {
    id: String,
    kind: String,
    title: String,
    subtitle: String,
    target_kind: TargetKind,
    target_route: String,
    target_id: String,
}
#[derive(Serialize, Type)]
pub struct Attention {
    reason: AttentionReason,
    target_kind: TargetKind,
    target_route: String,
    target_id: Option<String>,
}
#[derive(Serialize, Type, Default)]
pub struct ResourceCounts {
    skills: u32,
    plugins: u32,
    mcp: u32,
    managed: u32,
    abnormal: u32,
}
#[derive(Serialize, Type)]
pub struct QuotaSummary {
    instance_id: String,
    account_id: Option<String>,
    status: String,
    state: quota::QuotaState,
}
#[derive(Serialize, Type)]
pub struct OverviewSummary {
    quotas: Vec<QuotaSummary>,
    local_day: String,
    today: Option<UsageGroup>,
    trend: Vec<UsageGroup>,
    resources: ResourceCounts,
    attention: Vec<Attention>,
}

// The resource id groups installations. Inventory detail opens the binding id.
const INDEX: &str = r"
WITH entries(resource,id,kind,title,subtitle,status,binding) AS (
 SELECT id,id,'Skill',data->>'name',data->>'path',data->>'status',0 FROM skills
 UNION ALL
 SELECT resource,id,data->>'kind',
 coalesce(data->>'$.definition.Skill.name',data->>'$.definition.Plugin.name',data->>'$.definition.Mcp.key'),
 data->>'path',data->>'status',1 FROM local_entries WHERE data->>'kind' IN ('Skill','Plugin','Mcp')
 AND resource NOT IN (SELECT id FROM skills)
)";
fn route(kind: &str) -> &'static str {
    match kind {
        "Skill" => "skills",
        "Plugin" => "plugins",
        "Mcp" => "mcp",
        "Client" => "clients",
        "Project" => "projects",
        _ => unreachable!(),
    }
}
pub fn search(
    db: &Connection,
    query: &str,
    limit: Option<u32>,
) -> Result<Vec<SearchHit>, DesktopError> {
    let q = query.trim();
    let limit = limit.unwrap_or(20);
    if q.is_empty() || query.len() > 256 || !(1..=100).contains(&limit) {
        return Err(DesktopError::InvalidQuery);
    }
    let lower = q.to_lowercase();
    let matches = |value: &str| value.to_lowercase().contains(&lower);
    let mut hits = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut stmt = db.prepare(&format!(
        "{INDEX}
 SELECT resource,kind,title,subtitle,id,binding,0 FROM entries
 UNION ALL SELECT id,'Client',data->>'name',data->>'root',id,0,1 FROM agents
 UNION ALL SELECT id,kind,name,relative_path,id,0,2 FROM library_items
 ORDER BY 3,1,5"
    ))?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let title: String = r.get(2)?;
        let subtitle: String = r.get(3)?;
        if !matches(&title) && !matches(&subtitle) {
            continue;
        }
        let id: String = r.get(0)?;
        let kind: String = r.get(1)?;
        let target_kind = match r.get::<_, i32>(6)? {
            0 if r.get::<_, bool>(5)? => TargetKind::EntryBinding,
            0 => TargetKind::SkillResource,
            1 => TargetKind::Client,
            2 => TargetKind::LibraryItem,
            _ => unreachable!(),
        };
        if !seen.insert((target_kind, id.clone(), kind.clone())) {
            continue;
        }
        hits.push(SearchHit {
            id,
            target_kind,
            target_route: route(&kind).into(),
            kind,
            title,
            subtitle,
            target_id: r.get(4)?,
        });
        if hits.len() == limit as usize {
            break;
        }
    }
    for project in resources::inventory::projects(db).map_err(|_| DesktopError::Database)? {
        if matches(project.root()) || matches(&project.name) {
            hits.push(SearchHit {
                id: project.id.clone(),
                kind: "Project".into(),
                title: project.name.clone(),
                subtitle: project.root().into(),
                target_kind: TargetKind::Project,
                target_route: "projects".into(),
                target_id: project.id,
            });
        }
    }
    hits.sort_by(|a, b| (&a.title, &a.id).cmp(&(&b.title, &b.id)));
    hits.truncate(limit as usize);
    Ok(hits)
}

pub fn quotas(db: &Connection) -> Result<Vec<QuotaSummary>, DesktopError> {
    let mut quotas = vec![];
    let mut stmt = db.prepare(
        "WITH sources(id) AS (
            SELECT id FROM agents
            UNION ALL SELECT ?1 WHERE EXISTS(SELECT 1 FROM usage_sources WHERE instance_id=?1)
                OR EXISTS(SELECT 1 FROM quota_authorizations WHERE instance_id=?1)
            UNION ALL SELECT instance_id FROM quota_authorizations
                WHERE instance_id IN (?2,?3) AND authorized=1
            UNION ALL SELECT instance_id FROM quota_snapshots
                WHERE instance_id IN (?4,?5) AND account_id='' AND source='Local'
        )
        SELECT a.id,nullif(s.account_id,'') FROM sources a LEFT JOIN quota_snapshots s
        ON a.id=s.instance_id ORDER BY a.id,s.account_id",
    )?;
    let mut rows = stmt.query([
        crate::agents::antigravity::SOURCE,
        quota::zcode::BIGMODEL,
        quota::zcode::ZAI,
        crate::agents::workbuddy::CN,
        crate::agents::workbuddy::AI,
    ])?;
    while let Some(r) = rows.next()? {
        let instance_id: String = r.get(0)?;
        let account_id: Option<String> = r.get(1)?;
        let state = quota::get(db, &instance_id, account_id.as_deref())
            .map_err(|_| DesktopError::Database)?;
        quotas.push(QuotaSummary {
            instance_id,
            account_id,
            status: state.status.label().into(),
            state,
        });
    }
    Ok(quotas)
}

pub fn summary(
    db: &Connection,
    errors: (Option<DesktopError>, Option<DesktopError>),
) -> Result<OverviewSummary, DesktopError> {
    let quotas = quotas(db)?;
    // Compute both local midnights independently. The UTC offset may change
    // during the seven-day window, including on the current day.
    let (local_day, start_ms, end_ms): (String, i64, i64) = db.query_row(
        "SELECT date('now','localtime'),
             unixepoch('now','localtime','start of day','-6 days','utc')*1000,
             unixepoch('now','localtime','start of day','+1 day','utc')*1000",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let trend = usage::groups(
        db,
        UsageQuery {
            start_ms,
            end_ms,
            source_key: None,
            instance_id: None,
            client_family: None,
            client_instance: None,
            model: None,
            order_by_tokens: None,
            weekday_hour: None,
            project_id: None,
            account_id: None,
            dimension: UsageDimension::LocalDay,
            utc_offset_minutes: 0,
        },
        None,
        None,
    )
    .map_err(|_| DesktopError::Database)?;
    let today = trend
        .last()
        .filter(|r| r.bucket.as_deref() == Some(local_day.as_str()))
        .cloned();
    let mut resources=db.query_row(&format!("{INDEX} SELECT count(DISTINCT resource) FILTER(WHERE kind='Skill'),count(DISTINCT resource) FILTER(WHERE kind='Plugin'),count(DISTINCT resource) FILTER(WHERE kind='Mcp'),(SELECT count(*) FROM library_items) FROM entries"),[],|r|Ok(ResourceCounts{skills:r.get(0)?,plugins:r.get(1)?,mcp:r.get(2)?,managed:r.get(3)?,abnormal:0}))?;
    let mut abnormal = std::collections::HashSet::new();
    let mut attention=db.prepare(&format!("{INDEX}
 SELECT status,kind,min(id),binding,resource FROM entries WHERE status IN ('Missing','Invalid') GROUP BY resource,status ORDER BY resource,status"))?.query_map([],|r|{
        let target_kind=if r.get::<_,bool>(3)? {TargetKind::EntryBinding} else {TargetKind::SkillResource};
        abnormal.insert((target_kind,r.get::<_,String>(4)?));
        Ok(Attention{reason:if r.get::<_,String>(0)?=="Missing" {AttentionReason::Missing} else {AttentionReason::Invalid},target_kind,target_route:route(&r.get::<_,String>(1)?).into(),target_id:Some(r.get(2)?)})
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    use library::HealthIssue::*;
    let (items, links) = library::health_by_target(db).map_err(|_| DesktopError::Library)?;
    for (target_kind, issues, sql) in [
        (
            TargetKind::LibraryItem,
            items,
            "SELECT id,kind FROM library_items WHERE id=?",
        ),
        (
            TargetKind::Distribution,
            links,
            "SELECT i.id,i.kind FROM library_items i WHERE i.id IN (
                SELECT library_item_id FROM distributions WHERE id=?1
                UNION ALL SELECT library_item_id FROM mcp_distributions WHERE id=?1
            )",
        ),
    ] {
        let mut lookup = db.prepare(sql)?;
        for issue in issues {
            let (reason, id) = match issue {
                SourceMissing(id) => (AttentionReason::SourceMissing, id),
                BrokenLink(id) => (AttentionReason::BrokenLink, id),
                TargetDrift(id) => (AttentionReason::TargetDrift, id),
                InvalidReference(id) => (AttentionReason::InvalidReference, id),
            };
            let (item, kind): (String, String) =
                lookup.query_row([&id], |r| Ok((r.get(0)?, r.get(1)?)))?;
            abnormal.insert((TargetKind::LibraryItem, item));
            attention.push(Attention {
                reason,
                target_kind,
                target_route: route(&kind).into(),
                target_id: Some(id),
            });
        }
    }
    resources.abnormal = abnormal.len() as u32;
    for (error, reason) in [
        (errors.0, AttentionReason::WatcherError),
        (errors.1, AttentionReason::RefreshError),
    ] {
        if error.is_some() {
            attention.push(Attention {
                reason,
                target_kind: TargetKind::System,
                target_route: "settings".into(),
                target_id: None,
            })
        }
    }
    Ok(OverviewSummary {
        quotas,
        local_day,
        today,
        trend,
        resources,
        attention,
    })
}
#[test]
fn search_and_shared_summary() {
    let dir = tempfile::tempdir().unwrap();
    let db = crate::storage::open(&dir.path().join("skills.db")).unwrap();
    let project = dir.path().join("shared-project");
    std::fs::create_dir(&project).unwrap();
    resources::inventory::register_project(&db, &project).unwrap();
    db.execute_batch(r#"INSERT INTO agents VALUES('a','{"name":"shared-client","root":"r"}');
 INSERT INTO skills VALUES('s','{"name":"shared-skill","path":"p","status":"Invalid"}');
 INSERT INTO local_entries VALUES('b','p','a',NULL,'{"kind":"Plugin","definition":{"Plugin":{"name":"shared-plugin"}},"path":"p","status":"Normal"}'),('c','m','a',NULL,'{"kind":"Mcp","definition":{"Mcp":{"key":"shared-mcp"}},"path":"m","status":"Normal"}');"#).unwrap();
    let hits = search(&db, "SHARED", None).unwrap();
    assert_eq!(
        hits.iter().map(|x| x.kind.as_str()).collect::<Vec<_>>(),
        ["Client", "Mcp", "Plugin", "Project", "Skill"]
    );
    assert_eq!(search(&db, "shared", Some(1)).unwrap().len(), 1);
    for (q, n) in [(" ", 1), ("x", 0), ("x", 101), (&"a".repeat(257), 1)] {
        assert!(matches!(
            search(&db, q, Some(n)),
            Err(DesktopError::InvalidQuery)
        ))
    }
    db.execute_batch("INSERT INTO usage_sources VALUES('a','a');
    INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,semantics,input_uncached,output_total,speed_quality)
    VALUES('a','req','session',unixepoch('now')*1000,'Delta',41,23,'Unavailable');").unwrap();
    let overview = summary(&db, (None, None)).unwrap();
    let today = overview.today.as_ref().unwrap();
    assert_eq!(today.input_uncached, Some(41));
    assert_eq!(today.output_total, Some(23));
    assert_eq!(overview.trend[0].input_uncached, today.input_uncached);
    assert!(overview.quotas[0].state.snapshot.is_none());
    assert_eq!(overview.quotas[0].status, "Unavailable");
    assert_eq!(overview.resources.abnormal, 1);
    assert_eq!(overview.resources.mcp, 1);
    assert_eq!(
        serde_json::to_value(overview).unwrap(),
        serde_json::to_value(summary(&db, (None, None)).unwrap()).unwrap()
    );
}

#[test]
fn managed_search_and_targets() {
    let dir = tempfile::tempdir().unwrap();
    let db = crate::storage::open(&dir.path().join("skills.db")).unwrap();
    db.execute_batch(r#"INSERT INTO library_items(id,kind,name,relative_path,origin,version,identity) VALUES
    ('a','Plugin','Ä-1','a','Created','v','i'),('b','Mcp','Ä-2','b','Created','v','i'),('c','Skill','Ä-3','c','Created','v','i');
    INSERT INTO distributions(id,library_item_id,instance_id,scope,entry_path,expected_source_path,status) VALUES ('a','c','a','User','p','q','Invalid');
    INSERT INTO agents VALUES('a','{"name":"Ä-0","root":"r"}');"#).unwrap();
    let hits = search(&db, "ä-", Some(2)).unwrap();
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].target_kind, TargetKind::Client);
    assert_eq!(
        serde_json::to_value(&hits[1]).unwrap(),
        serde_json::json!({"id":"a","kind":"Plugin","title":"Ä-1","subtitle":"a","target_kind":"LibraryItem","target_route":"plugins","target_id":"a"})
    );
    assert_eq!(
        search(&db, "ä-", Some(100))
            .unwrap()
            .iter()
            .map(|h| h.target_route.as_str())
            .collect::<Vec<_>>(),
        ["clients", "plugins", "mcp", "skills"]
    );
    assert!(search(&db, &"ä".repeat(128), None).is_ok());
    assert!(search(&db, &"ä".repeat(129), None).is_err());
    let state = summary(
        &db,
        (Some(DesktopError::Database), Some(DesktopError::Usage)),
    )
    .unwrap();
    assert_eq!(state.resources.abnormal, 3);
    assert_eq!(state.attention.len(), 6);
    assert!(
        state
            .attention
            .iter()
            .any(|a| a.target_kind == TargetKind::Distribution
                && a.target_route == "skills"
                && a.target_id.as_deref() == Some("a"))
    );
    assert!(
        state
            .attention
            .iter()
            .any(|a| a.target_kind == TargetKind::LibraryItem && a.target_route == "plugins")
    );
}
