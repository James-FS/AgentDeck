use super::*;
#[derive(Deserialize, Type)]
pub enum UsageDimension {
    Trend,
    Hour,
    Month,
    LocalDay,
    Model,
    Agent,
    Project,
    Account,
    Heatmap,
    Session,
}
#[derive(Deserialize, Type)]
pub struct UsageQuery {
    #[specta(type=f64)]
    pub start_ms: i64,
    #[specta(type=f64)]
    pub end_ms: i64,
    pub source_key: Option<String>,
    pub instance_id: Option<String>,
    // None selects every model. An empty string selects records without a model.
    pub model: Option<String>,
    pub order_by_tokens: Option<bool>,
    // Same weekday-hour key as Heatmap (for example 0-09 = Sunday 09:00).
    pub weekday_hour: Option<String>,
    // Absolute registered root, "unassigned" for NULL, or None for all.
    pub project_id: Option<String>,
    pub account_id: Option<String>,
    pub dimension: UsageDimension,
    pub utc_offset_minutes: i32,
}
#[derive(Deserialize, Type)]
pub struct ClearScope {
    #[specta(type=f64)]
    pub start_ms: i64,
    #[specta(type=f64)]
    pub end_ms: i64,
    pub source_key: Option<String>,
    pub session_id: Option<String>,
}
#[derive(Serialize, Type, Debug, Clone)]
pub struct UsageGroup {
    pub bucket: Option<String>,
    pub models: Vec<String>,
    #[specta(type=f64)]
    pub start_ms: i64,
    #[specta(type=f64)]
    pub end_ms: i64,
    pub instance_id: Option<String>,
    pub account_id: Option<String>,
    pub project_id: Option<String>,
    pub requests: u32,
    #[specta(type=Option<f64>)]
    pub input_uncached: Option<i64>,
    #[specta(type=Option<f64>)]
    pub output_total: Option<i64>,
    #[specta(type=Option<f64>)]
    pub cache_read: Option<i64>,
    #[specta(type=Option<f64>)]
    pub cache_write: Option<i64>,
    #[specta(type=Option<f64>)]
    pub reasoning: Option<i64>,
    pub measured_tps: Option<f64>,
    pub estimated_tps: Option<f64>,
    pub unavailable: u32,
    pub avg_ttft_ms: Option<f64>,
    pub avg_request_ms: Option<f64>,
    pub measured_samples: u32,
    pub estimated_samples: u32,
    pub ttft_samples: u32,
    pub duration_samples: u32,
    pub cache_samples: u32,
    #[specta(type=Option<f64>)]
    pub cache_hits: Option<i64>,
    #[specta(type=Option<f64>)]
    pub cache_input: Option<i64>,
    pub complete_tokens: u32,
}
// The breakdown is fetched only when the model stack is visible. Its
// filters, calendar boundaries and token arithmetic match the main query.
const FILTERED: &str = "FROM usage_records JOIN usage_sources USING(source_key)
            WHERE occurred_at_ms >= ?1 AND occurred_at_ms < ?2
              AND (?3 IS NULL OR source_key = ?3) AND (?4 IS NULL OR instance_id = ?4)
              AND (?5 IS NULL OR model = ?5 OR (?5 = '' AND model IS NULL))
              AND (?6 IS NULL OR project_id = ?6 OR (?6 = 'unassigned' AND project_id IS NULL))
              AND (?7 IS NULL OR account_id = ?7)
              AND (?9 IS NULL OR strftime('%w-%H',occurred_at_ms/1000.0+?8*60,'unixepoch') = ?9)";
const RECORDED_TOKENS: &str = "sum(CASE WHEN coalesce(input_uncached, cache_read, cache_write, output_total) IS NOT NULL THEN coalesce(input_uncached,0)+coalesce(cache_read,0)+coalesce(cache_write,0)+coalesce(output_total,0) END)";

fn date_bucket(dimension: &UsageDimension) -> UsageResult<&'static str> {
    Ok(match dimension {
        UsageDimension::Trend => "date(occurred_at_ms/1000.0+?8*60,'unixepoch')",
        UsageDimension::LocalDay => "date(occurred_at_ms/1000.0,'unixepoch','localtime')",
        UsageDimension::Hour => "strftime('%Y-%m-%dT%H',occurred_at_ms/1000.0+?8*60,'unixepoch')",
        UsageDimension::Month => "strftime('%Y-%m',occurred_at_ms/1000.0+?8*60,'unixepoch')",
        _ => return Err(UsageError::InvalidRange),
    })
}

#[derive(Serialize, Type, Debug)]
pub struct ModelBucket {
    pub bucket: String,
    pub model: Option<String>,
    #[specta(type=Option<f64>)]
    pub tokens: Option<i64>,
}

pub fn model_buckets(db: &Connection, q: UsageQuery) -> UsageResult<Vec<ModelBucket>> {
    if q.start_ms >= q.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let bucket = date_bucket(&q.dimension)?;
    let mut stmt = db.prepare(&format!(
        "SELECT {bucket},model,{RECORDED_TOKENS} {FILTERED}
        GROUP BY 1,2 ORDER BY 1,2"
    ))?;
    let groups = stmt.query_map(
        params![
            q.start_ms,
            q.end_ms,
            q.source_key,
            q.instance_id,
            q.model,
            q.project_id,
            q.account_id,
            q.utc_offset_minutes,
            q.weekday_hour
        ],
        |r| {
            Ok(ModelBucket {
                bucket: r.get(0)?,
                model: r.get(1)?,
                tokens: r.get(2)?,
            })
        },
    )?;
    Ok(groups.collect::<Result<_, _>>()?)
}

pub fn groups(
    db: &Connection,
    q: UsageQuery,
    page: Option<u32>,
    session: Option<String>,
) -> UsageResult<Vec<UsageGroup>> {
    if q.start_ms >= q.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let bucket = match q.dimension {
        UsageDimension::Heatmap => "strftime('%w-%H',occurred_at_ms/1000.0+?8*60,'unixepoch')",
        UsageDimension::Model => "model",
        UsageDimension::Agent => "instance_id",
        UsageDimension::Project => "project_id",
        UsageDimension::Account => "account_id",
        UsageDimension::Session => "json_array(source_key,session_id)",
        _ => date_bucket(&q.dimension)?,
    };
    let order: &str = match (page, q.order_by_tokens) {
        (Some(_), Some(true)) => &format!("{RECORDED_TOKENS} DESC, max(occurred_at_ms) DESC, 1"),
        (Some(_), _) => "max(occurred_at_ms) DESC, 1",
        _ => "1",
    };
    // The ratio must use the same rows on both sides. A missing cache-write
    // counter is only optional for clients with an inclusive prompt counter.
    let sql = format!(
        "WITH scoped AS (
            SELECT *, CASE
                WHEN semantics IN ('ClaudeUncachedSplit','HarnessSplit','KimiSplit','OpenCodeSplit')
                    THEN input_uncached + cache_read + cache_write
                WHEN semantics IN ('CodexDeltaOrSnapshot','CodexThread') THEN input_uncached + cache_read + coalesce(cache_write,0)
                WHEN semantics IN ('DeepSeekInclusivePrompt','GeminiInclusivePrompt')
                    THEN input_uncached + cache_read
            END AS full_input
            {FILTERED}
              AND (?10 IS NULL OR json_array(source_key,session_id) = ?10)
        )
        SELECT {bucket}, json_group_array(DISTINCT model), min(occurred_at_ms), max(occurred_at_ms),
            CASE WHEN count(DISTINCT instance_id)=1 THEN min(instance_id) END,
            CASE WHEN count(DISTINCT account_id)=1 AND count(account_id)=count(*) THEN min(account_id) END,
            CASE WHEN count(DISTINCT project_id)=1 AND count(project_id)=count(*) THEN min(project_id) END, count(*),
            sum(input_uncached), sum(output_total), sum(cache_read), sum(cache_write), sum(reasoning),
            1000.0*sum(output_total) FILTER(WHERE speed_quality='Measured')/sum(effective_ms) FILTER(WHERE speed_quality='Measured'),
            1000.0*sum(output_total) FILTER(WHERE speed_quality='Estimated')/sum(effective_ms) FILTER(WHERE speed_quality='Estimated'),
            sum(speed_quality='Unavailable'), avg(ttft_ms), avg(request_duration_ms),
            sum(speed_quality='Measured'), sum(speed_quality='Estimated'), count(ttft_ms), count(request_duration_ms),
            count(*) FILTER(WHERE full_input>0), sum(cache_read) FILTER(WHERE full_input>0),
            sum(full_input) FILTER(WHERE full_input>0), count(*) FILTER(WHERE full_input IS NOT NULL AND output_total IS NOT NULL)
        FROM scoped GROUP BY 1 ORDER BY {order} LIMIT ?11 OFFSET ?12"
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![
        q.start_ms,
        q.end_ms,
        q.source_key,
        q.instance_id,
        q.model,
        q.project_id,
        q.account_id,
        q.utc_offset_minutes,
        q.weekday_hour,
        session,
        if page.is_some() { 50 } else { -1 },
        page.unwrap_or_default(),
    ])?;
    let mut out = vec![];
    while let Some(r) = rows.next()? {
        let models: Vec<Option<String>> =
            serde_json::from_str(&r.get::<_, String>(1)?).map_err(|_| UsageError::Database)?;
        out.push(UsageGroup {
            bucket: r.get(0)?,
            models: models.into_iter().flatten().collect(),
            start_ms: r.get(2)?,
            end_ms: r.get(3)?,
            instance_id: r.get(4)?,
            account_id: r.get(5)?,
            project_id: r.get(6)?,
            requests: r.get(7)?,
            input_uncached: r.get(8)?,
            output_total: r.get(9)?,
            cache_read: r.get(10)?,
            cache_write: r.get(11)?,
            reasoning: r.get(12)?,
            measured_tps: r.get(13)?,
            estimated_tps: r.get(14)?,
            unavailable: r.get(15)?,
            avg_ttft_ms: r.get(16)?,
            avg_request_ms: r.get(17)?,
            measured_samples: r.get(18)?,
            estimated_samples: r.get(19)?,
            ttft_samples: r.get(20)?,
            duration_samples: r.get(21)?,
            cache_samples: r.get(22)?,
            cache_hits: r.get(23)?,
            cache_input: r.get(24)?,
            complete_tokens: r.get(25)?,
        })
    }
    Ok(out)
}
pub fn session(db: &Connection, id: String) -> UsageResult<Option<UsageGroup>> {
    Ok(groups(
        db,
        UsageQuery {
            start_ms: i64::MIN,
            end_ms: i64::MAX,
            source_key: None,
            instance_id: None,
            model: None,
            order_by_tokens: None,
            weekday_hour: None,
            project_id: None,
            account_id: None,
            dimension: UsageDimension::Session,
            utc_offset_minutes: 0,
        },
        None,
        Some(id),
    )?
    .pop())
}
pub fn clear(db: &mut Connection, s: ClearScope) -> UsageResult<u32> {
    if s.start_ms >= s.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let tx = db.transaction()?;
    let p = params![s.start_ms, s.end_ms, s.source_key, s.session_id];
    tx.execute("INSERT INTO usage_exclusions VALUES(?,?,?,?)", p)?;
    let n=tx.execute("DELETE FROM usage_records WHERE occurred_at_ms>=?1 AND occurred_at_ms<?2 AND (?3 IS NULL OR source_key=?3) AND (?4 IS NULL OR session_id=?4)",p)?;
    tx.commit()?;
    Ok(n as u32)
}
