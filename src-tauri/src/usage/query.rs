use super::*;
#[derive(Deserialize, Type, Copy, Clone)]
pub enum UsageDimension {
    Trend,
    Hour,
    Month,
    LocalDay,
    Model,
    Agent,
    Client,
    ClientInstance,
    Project,
    Account,
    Heatmap,
    Session,
}
#[derive(Deserialize, Type, Clone)]
pub struct UsageQuery {
    #[specta(type=f64)]
    pub start_ms: i64,
    #[specta(type=f64)]
    pub end_ms: i64,
    pub source_key: Option<String>,
    pub instance_id: Option<String>,
    // Stable recorded client family and exact observed instance; the legacy
    // instance_id aliases retain their existing semantics for older routes.
    pub client_family: Option<String>,
    pub client_instance: Option<String>,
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
    pub turn_samples: u32,
    pub turn_ttft_samples: u32,
    pub avg_turn_ms: Option<f64>,
    pub avg_turn_ttft_ms: Option<f64>,
    pub turn_tps: Option<f64>,
}
// Keep categorization in the query boundary: records can outlive inventory
// registration. Never derive a client from model names or mutable labels.
const CLIENT_FAMILY: &str = "CASE
    WHEN instance_id='codex' OR instr(instance_id,'codex:')=1 THEN 'codex'
    WHEN instance_id='claude-code' OR instr(instance_id,'claude-code:')=1 THEN 'claude-code'
    WHEN instance_id='deepseek-harness' OR instr(instance_id,'deepseek-harness:')=1 THEN 'deepseek-harness'
    WHEN instance_id IN ('antigravity','antigravity:desktop','antigravity:cli') THEN 'antigravity'
    WHEN instance_id IN ('workbuddy','workbuddy:cn','workbuddy:ai') THEN 'workbuddy'
    WHEN instance_id IN ('zcode','kimi-code','gemini-cli','opencode') THEN instance_id
    ELSE 'instance:'||instance_id END";
const CLIENT_INSTANCE: &str = "CASE
    WHEN instance_id='antigravity' AND semantics='AntigravityDesktopSplit' THEN 'antigravity:desktop'
    WHEN instance_id='antigravity' AND semantics='AntigravityCliSplit' THEN 'antigravity:cli'
    ELSE instance_id END";
const LEGACY_FILTERED: &str = "FROM usage_records JOIN usage_sources USING(source_key)
            WHERE occurred_at_ms >= ?1 AND occurred_at_ms < ?2
              AND (?3 IS NULL OR source_key = ?3) AND (?4 IS NULL OR instance_id = ?4
                OR (?4='workbuddy' AND instance_id IN ('workbuddy:cn','workbuddy:ai'))
                OR (?4='antigravity:desktop' AND semantics='AntigravityDesktopSplit')
                OR (?4='antigravity:cli' AND semantics='AntigravityCliSplit'))
              AND (?5 IS NULL OR model = ?5 OR (?5 = '' AND model IS NULL))
              AND (?6 IS NULL OR project_id = ?6 OR (?6 = 'unassigned' AND project_id IS NULL))
              AND (?7 IS NULL OR account_id = ?7)
              AND (?9 IS NULL OR strftime('%w-%H',occurred_at_ms/1000.0+?8*60,'unixepoch') = ?9)";
fn filtered(family: u32) -> String {
    let instance = family + 1;
    format!(
        "{LEGACY_FILTERED} AND (?{family} IS NULL OR ({CLIENT_FAMILY})=?{family})
        AND (?{instance} IS NULL OR ({CLIENT_INSTANCE})=?{instance})"
    )
}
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

// Trend breakdowns share the main query filters, calendar and token arithmetic.
pub fn model_buckets(db: &Connection, q: UsageQuery) -> UsageResult<Vec<ModelBucket>> {
    if q.start_ms >= q.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let bucket = date_bucket(&q.dimension)?;
    let mut stmt = db.prepare(&format!(
        "SELECT {bucket},model,{RECORDED_TOKENS} {} GROUP BY 1,2 ORDER BY 1,2",
        filtered(10)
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
            q.weekday_hour,
            q.client_family,
            q.client_instance,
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

#[derive(Serialize, Type, Debug)]
pub struct ClientBucket {
    pub bucket: String,
    pub client: String,
    #[specta(type=Option<f64>)]
    pub tokens: Option<i64>,
}

pub fn client_buckets(db: &Connection, q: UsageQuery) -> UsageResult<Vec<ClientBucket>> {
    if q.start_ms >= q.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let bucket = date_bucket(&q.dimension)?;
    let mut stmt = db.prepare(&format!(
        "SELECT {bucket},{CLIENT_FAMILY},{RECORDED_TOKENS} {} GROUP BY 1,2 ORDER BY 1,2",
        filtered(10)
    ))?;
    let rows = stmt.query_map(
        params![
            q.start_ms,
            q.end_ms,
            q.source_key,
            q.instance_id,
            q.model,
            q.project_id,
            q.account_id,
            q.utc_offset_minutes,
            q.weekday_hour,
            q.client_family,
            q.client_instance,
        ],
        |r| {
            Ok(ClientBucket {
                bucket: r.get(0)?,
                client: r.get(1)?,
                tokens: r.get(2)?,
            })
        },
    )?;
    Ok(rows.collect::<Result<_, _>>()?)
}

#[derive(Serialize, Type, Debug)]
pub struct ClientUsage {
    pub clients: Vec<UsageGroup>,
    // Composite JSON [family, instance] stable keys, not display labels.
    pub instances: Vec<UsageGroup>,
}

// The two disjoint aggregates share an index snapshot and the same filter.
// Family throughput/cache/turn metrics are calculated from eligible records,
// not averages of the per-instance ratios.
pub fn client_usage(db: &Connection, mut q: UsageQuery) -> UsageResult<ClientUsage> {
    let tx = db.unchecked_transaction()?;
    q.dimension = UsageDimension::Client;
    let clients = groups(&tx, q.clone(), None, None)?;
    q.dimension = UsageDimension::ClientInstance;
    let instances = groups(&tx, q, None, None)?;
    tx.commit()?;
    Ok(ClientUsage { clients, instances })
}

pub fn groups(
    db: &Connection,
    q: UsageQuery,
    page: Option<u32>,
    session: Option<(&str, &str)>,
) -> UsageResult<Vec<UsageGroup>> {
    if q.start_ms >= q.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let client_instance_bucket = format!("json_array({CLIENT_FAMILY},{CLIENT_INSTANCE})");
    let bucket = match q.dimension {
        UsageDimension::Heatmap => "strftime('%w-%H',occurred_at_ms/1000.0+?8*60,'unixepoch')",
        UsageDimension::Model => "model",
        UsageDimension::Agent => {
            "CASE WHEN instance_id IN ('workbuddy:cn','workbuddy:ai') AND (?4 IS NULL OR ?4='workbuddy') THEN 'workbuddy' ELSE instance_id END"
        }
        UsageDimension::Client => CLIENT_FAMILY,
        UsageDimension::ClientInstance => client_instance_bucket.as_str(),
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
    // A selected session has a known composite key. Keep the predicates
    // sargable so its summary and performance evidence use usage_session
    // rather than evaluating a JSON expression over the historical time range.
    let session_filter = if session.is_some() {
        "AND source_key = ?10 AND session_id = ?13"
    } else {
        "AND ?10 IS NULL AND ?13 IS NULL"
    };
    // The ratio must use the same rows on both sides. A missing cache-write
    // counter is only optional for clients with an inclusive prompt counter.
    let filtered = filtered(14);
    let sql = format!(
        "WITH scoped AS (
            SELECT *, {bucket} AS grp, CASE
                WHEN semantics IN ('ClaudeUncachedSplit','HarnessSplit','KimiSplit','OpenCodeSplit','AntigravityDesktopSplit','AntigravityCliSplit','ZCodeInclusiveInput')
                    THEN input_uncached + cache_read + cache_write
                WHEN semantics IN ('CodexDeltaOrSnapshot','CodexThread','WorkBuddyInclusiveInput') THEN input_uncached + cache_read + coalesce(cache_write,0)
                WHEN semantics IN ('DeepSeekInclusivePrompt','GeminiInclusivePrompt')
                    THEN input_uncached + cache_read
            END AS full_input
            {filtered}
              {session_filter}
        ), complete_turns AS (
            SELECT grp, t.duration_ms, t.first_ms, sum(s.output_total) AS output
            FROM scoped s JOIN usage_turns t USING(source_key,session_id,turn_id)
            GROUP BY grp, t.source_key, t.session_id, t.turn_id
            HAVING count(*)=t.records
        ), timing AS (
            SELECT grp AS label, count(*) AS samples, count(first_ms) AS ttfts,
                   avg(duration_ms) AS elapsed, avg(first_ms) AS first_token,
                   1000.0*sum(output)/sum(duration_ms) AS throughput
            FROM complete_turns GROUP BY grp
        )
        SELECT grp, json_group_array(DISTINCT model), min(occurred_at_ms), max(occurred_at_ms),
            CASE WHEN count(DISTINCT instance_id)=1 THEN min(instance_id) END,
            CASE WHEN count(DISTINCT account_id)=1 AND count(account_id)=count(*) THEN min(account_id) END,
            CASE WHEN count(DISTINCT project_id)=1 AND count(project_id)=count(*) THEN min(project_id) END, count(*),
            sum(input_uncached), sum(output_total), sum(cache_read), sum(cache_write), sum(reasoning),
            1000.0*sum(output_total) FILTER(WHERE speed_quality='Measured')/sum(effective_ms) FILTER(WHERE speed_quality='Measured'),
            1000.0*sum(output_total) FILTER(WHERE speed_quality='Estimated')/sum(effective_ms) FILTER(WHERE speed_quality='Estimated'),
            sum(speed_quality='Unavailable'), avg(ttft_ms), avg(request_duration_ms),
            sum(speed_quality='Measured'), sum(speed_quality='Estimated'), count(ttft_ms), count(request_duration_ms),
            count(*) FILTER(WHERE full_input>0), sum(cache_read) FILTER(WHERE full_input>0),
            sum(full_input) FILTER(WHERE full_input>0), count(*) FILTER(WHERE full_input IS NOT NULL AND output_total IS NOT NULL),
            coalesce(samples,0), coalesce(ttfts,0), elapsed, first_token, throughput
        FROM scoped LEFT JOIN timing ON timing.label IS scoped.grp GROUP BY 1 ORDER BY {order} LIMIT ?11 OFFSET ?12"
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
        session.map(|(source, _)| source),
        if page.is_some() { 50 } else { -1 },
        page.unwrap_or_default(),
        session.map(|(_, id)| id),
        q.client_family,
        q.client_instance,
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
            turn_samples: r.get(26)?,
            turn_ttft_samples: r.get(27)?,
            avg_turn_ms: r.get(28)?,
            avg_turn_ttft_ms: r.get(29)?,
            turn_tps: r.get(30)?,
        })
    }
    Ok(out)
}
pub(super) fn whole_session() -> UsageQuery {
    UsageQuery {
        start_ms: i64::MIN,
        end_ms: i64::MAX,
        source_key: None,
        instance_id: None,
        client_family: None,
        client_instance: None,
        model: None,
        order_by_tokens: None,
        weekday_hour: None,
        project_id: None,
        account_id: None,
        dimension: UsageDimension::Session,
        utc_offset_minutes: 0,
    }
}

pub fn session(db: &Connection, id: String) -> UsageResult<Option<UsageGroup>> {
    let Ok((source, session)) = serde_json::from_str::<(String, String)>(&id) else {
        return Ok(None);
    };
    Ok(groups(db, whole_session(), None, Some((&source, &session)))?.pop())
}

#[derive(Debug, PartialEq, Serialize, Type)]
pub enum PerformanceEvidence {
    GenerationInterval,
    RequestDuration,
    MissingOutput,
    InvalidTiming,
    HistoricalUnknown,
}

#[derive(Debug, Serialize, Type)]
pub struct PerformanceRecord {
    pub record_key: String,
    #[specta(type=f64)]
    pub occurred_at_ms: i64,
    pub model: Option<String>,
    #[specta(type=Option<f64>)]
    pub output_tokens: Option<i64>,
    #[specta(type=Option<f64>)]
    pub effective_ms: Option<i64>,
    #[specta(type=Option<f64>)]
    pub ttft_ms: Option<i64>,
    #[specta(type=Option<f64>)]
    pub request_duration_ms: Option<i64>,
    pub speed: Option<f64>,
    pub evidence: PerformanceEvidence,
}

#[derive(Serialize, Type)]
pub struct SessionPerformance {
    pub summary: Option<UsageGroup>,
    pub records: Vec<PerformanceRecord>,
    pub next: Option<u32>,
}

#[derive(Serialize, Type)]
pub struct RecentPerformance {
    pub instance_id: String,
    pub session_key: String,
    pub record: PerformanceRecord,
}

pub fn recent_codex_performance(db: &Connection) -> UsageResult<Option<RecentPerformance>> {
    Ok(db
        .query_row(
            "SELECT record_key, occurred_at_ms, model, output_total, effective_ms, ttft_ms,
                    request_duration_ms, output_speed_tps, speed_quality, instance_id, json_array(source_key,session_id)
         FROM usage_records JOIN usage_sources USING(source_key)
         WHERE semantics IN ('CodexDeltaOrSnapshot','CodexThread')
         ORDER BY occurred_at_ms DESC, source_key, record_key DESC LIMIT 1",
            [],
            |row| Ok(RecentPerformance { record: performance_record(row)?, instance_id: row.get(9)?, session_key: row.get(10)? }),
        )
        .optional()?)
}

fn performance_record(row: &rusqlite::Row<'_>) -> rusqlite::Result<PerformanceRecord> {
    let output_tokens: Option<i64> = row.get(3)?;
    let request_duration_ms: Option<i64> = row.get(6)?;
    let quality: String = row.get(8)?;
    let evidence = match quality.as_str() {
        "Measured" => PerformanceEvidence::GenerationInterval,
        "Estimated" => PerformanceEvidence::RequestDuration,
        "Unavailable" if output_tokens.is_none() => PerformanceEvidence::MissingOutput,
        "Unavailable" if request_duration_ms.is_some_and(|ms| ms <= 0) => {
            PerformanceEvidence::InvalidTiming
        }
        "Unavailable" => PerformanceEvidence::HistoricalUnknown,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(PerformanceRecord {
        record_key: row.get(0)?,
        occurred_at_ms: row.get(1)?,
        model: row.get(2)?,
        output_tokens,
        effective_ms: row.get(4)?,
        ttft_ms: row.get(5)?,
        request_duration_ms,
        speed: row.get(7)?,
        evidence,
    })
}

pub fn session_performance(
    db: &Connection,
    session_id: String,
    filters: Option<UsageQuery>,
    offset: u32,
) -> UsageResult<SessionPerformance> {
    const PAGE: u32 = 50;
    let (source, session): (String, String) =
        serde_json::from_str(&session_id).map_err(|_| UsageError::InvalidRange)?;
    let mut query = filters.unwrap_or_else(whole_session);
    query.dimension = UsageDimension::Session;
    let tx = db.unchecked_transaction()?;
    let records = {
        let filtered = filtered(14);
        let sql = format!(
            "SELECT record_key, occurred_at_ms, model, output_total, effective_ms, ttft_ms,
                    request_duration_ms, output_speed_tps, speed_quality {filtered}
             AND source_key=?10 AND session_id=?11
             ORDER BY occurred_at_ms DESC, record_key DESC LIMIT ?12 OFFSET ?13"
        );
        let mut stmt = tx.prepare(&sql)?;
        let rows = stmt.query_map(
            params![
                query.start_ms,
                query.end_ms,
                query.source_key,
                query.instance_id,
                query.model,
                query.project_id,
                query.account_id,
                query.utc_offset_minutes,
                query.weekday_hour,
                source,
                session,
                PAGE + 1,
                offset,
                query.client_family,
                query.client_instance,
            ],
            performance_record,
        )?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let summary = groups(&tx, query, None, Some((&source, &session)))?.pop();
    tx.commit()?;
    let next = (records.len() > PAGE as usize)
        .then(|| offset.checked_add(PAGE))
        .flatten();
    Ok(SessionPerformance {
        summary,
        records: records.into_iter().take(PAGE as usize).collect(),
        next,
    })
}
pub fn clear(db: &mut Connection, s: ClearScope) -> UsageResult<u32> {
    if s.start_ms >= s.end_ms {
        return Err(UsageError::InvalidRange);
    }
    let tx = db.transaction()?;
    let p = params![s.start_ms, s.end_ms, s.source_key, s.session_id];
    tx.execute("INSERT INTO usage_exclusions VALUES(?,?,?,?)", p)?;
    tx.execute(
        "DELETE FROM usage_turns WHERE (source_key,session_id,turn_id) IN
        (SELECT source_key,session_id,turn_id FROM usage_records WHERE turn_id IS NOT NULL
         AND occurred_at_ms>=?1 AND occurred_at_ms<?2 AND (?3 IS NULL OR source_key=?3)
         AND (?4 IS NULL OR session_id=?4))",
        p,
    )?;
    let n=tx.execute("DELETE FROM usage_records WHERE occurred_at_ms>=?1 AND occurred_at_ms<?2 AND (?3 IS NULL OR source_key=?3) AND (?4 IS NULL OR session_id=?4)",p)?;
    tx.commit()?;
    Ok(n as u32)
}
