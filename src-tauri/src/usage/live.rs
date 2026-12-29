//! Rolling read model. No conversation text, new timer or persistent log.
use super::*;
use std::collections::BTreeMap;

pub const HOUR: i64 = 3600000;

#[derive(Serialize, Type, Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Started,
    Completed,
    Aborted,
}

#[derive(Serialize, Type, Clone)]
pub struct Activity {
    pub phase: Phase,
    #[specta(type=f64)]
    pub at: i64,
}

pub type ActivityMap = BTreeMap<(String, String), Activity>;

#[derive(Serialize, Type)]
pub struct LivePoint {
    #[specta(type=f64)]
    at: i64,
    #[specta(type=Option<f64>)]
    tokens: Option<i64>,
    #[specta(type=Option<f64>)]
    output: Option<i64>,
}

#[derive(Serialize, Type)]
pub struct LiveSession {
    instance: String,
    session: String,
    project: Option<String>,
    model: Option<String>,
    points: Vec<LivePoint>,
    activity: Option<Activity>,
}

#[derive(Serialize, Type)]
pub struct LiveTurn {
    instance: String,
    model: Option<String>,
    #[specta(type=f64)]
    last_record: i64,
    #[specta(type=Option<f64>)]
    first_ms: Option<i64>,
    #[specta(type=f64)]
    duration_ms: i64,
    tps: f64,
}

#[derive(Serialize, Type)]
pub struct LiveMonitor {
    pub sessions: Vec<LiveSession>,
    pub latest: Option<LiveTurn>,
    #[specta(type=Option<f64>)]
    pub today: Option<i64>,
}

fn session(instance: String, session: String) -> LiveSession {
    LiveSession {
        instance,
        session,
        project: None,
        model: None,
        points: Vec::new(),
        activity: None,
    }
}

pub fn snapshot(db: &Connection, now: i64, events: ActivityMap) -> UsageResult<LiveMonitor> {
    let tx = db.unchecked_transaction()?;
    let mut sessions = BTreeMap::new();
    for ((source, id), event) in events {
        if event.at > now - HOUR && event.at <= now {
            let mut row = session(source.clone(), id.clone());
            row.activity = Some(event);
            sessions.insert((source, id), row);
        }
    }
    {
        let mut stmt=tx.prepare(
            "SELECT r.source_key, r.session_id, s.instance_id, r.model, r.project_id, r.occurred_at_ms,
                CASE WHEN coalesce(input_uncached,cache_read,cache_write,output_total) IS NOT NULL
                    THEN coalesce(input_uncached,0)+coalesce(cache_read,0)+coalesce(cache_write,0)+coalesce(output_total,0) END,
                output_total, t.turn_id IS NOT NULL
             FROM usage_records r JOIN usage_sources s USING(source_key)
             LEFT JOIN usage_turns t USING(source_key,session_id,turn_id)
             WHERE occurred_at_ms>?1 AND occurred_at_ms<=?2 ORDER BY occurred_at_ms, r.rowid")?;
        let mut rows = stmt.query(params![now - HOUR, now])?;
        while let Some(r) = rows.next()? {
            let source: String = r.get(0)?;
            let id: String = r.get(1)?;
            let instance = r.get(2)?;
            let entry = sessions
                .entry((source, id.clone()))
                .or_insert_with(|| session(instance, id));
            entry.model = r.get(3)?;
            entry.project = r.get::<_, Option<String>>(4)?.and_then(|path| {
                std::path::Path::new(&path)
                    .file_name()
                    .map(|p| p.to_string_lossy().into_owned())
            });
            let at = r.get(5)?;
            if entry
                .activity
                .as_ref()
                .is_none_or(|event| event.at < at && event.phase != Phase::Started)
            {
                entry.activity = r.get::<_, bool>(8)?.then_some(Activity {
                    phase: Phase::Completed,
                    at,
                });
            }
            entry.points.push(LivePoint {
                at,
                tokens: r.get(6)?,
                output: r.get(7)?,
            });
        }
    }
    // A start can precede the first usage event. An end without usage does not
    // restore a session removed by the user's retention policy.
    sessions.retain(|_, s| {
        !s.points.is_empty()
            || s.activity
                .as_ref()
                .is_some_and(|e| e.phase == Phase::Started)
    });
    let latest = tx
        .query_row(
            "WITH last AS (
            SELECT r.source_key,r.session_id,r.turn_id,r.model,r.occurred_at_ms,
                   t.first_ms,t.duration_ms,t.records
            FROM usage_records r JOIN usage_turns t USING(source_key,session_id,turn_id)
            WHERE occurred_at_ms<=?1 ORDER BY occurred_at_ms DESC,r.rowid DESC LIMIT 1)
         SELECT s.instance_id,last.model,last.occurred_at_ms,last.first_ms,last.duration_ms,
                1000.0*sum(r.output_total)/last.duration_ms
         FROM last JOIN usage_records r USING(source_key,session_id,turn_id)
            JOIN usage_sources s USING(source_key)
         HAVING count(*)=last.records AND max(r.occurred_at_ms)<=?1",
            [now],
            |r| {
                Ok(LiveTurn {
                    instance: r.get(0)?,
                    model: r.get(1)?,
                    last_record: r.get(2)?,
                    first_ms: r.get(3)?,
                    duration_ms: r.get(4)?,
                    tps: r.get(5)?,
                })
            },
        )
        .optional()?;
    let today=tx.query_row(
        "SELECT sum(coalesce(input_uncached,0)+coalesce(cache_read,0)+coalesce(cache_write,0)+coalesce(output_total,0))
         FROM usage_records WHERE occurred_at_ms>=unixepoch(?1/1000,'unixepoch','localtime','start of day','utc')*1000 AND occurred_at_ms<=?1
         AND coalesce(input_uncached,cache_read,cache_write,output_total) IS NOT NULL",
        [now],|r|r.get(0))?;
    tx.commit()?;
    Ok(LiveMonitor {
        sessions: sessions.into_values().collect(),
        latest,
        today,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_snapshot_is_scoped_by_source_and_keeps_the_entire_completed_turn() {
        let tmp = tempfile::tempdir().unwrap();
        let db = crate::storage::open(&tmp.path().join("live.db")).unwrap();
        let now = 1_800_000_000_000i64;
        db.execute_batch("INSERT INTO usage_sources VALUES('a','one'),('b','two')")
            .unwrap();
        assert!(
            snapshot(&db, now, ActivityMap::new())
                .unwrap()
                .latest
                .is_none()
        );
        for (source, id, at, output) in [
            ("a", "1", now - HOUR, 20),
            ("a", "2", now, 10),
            ("b", "1", now - 10, 3),
        ] {
            db.execute("INSERT INTO usage_records(source_key,record_key,session_id,turn_id,occurred_at_ms,semantics,input_uncached,cache_read,cache_write,output_total,reasoning,speed_quality)
             VALUES(?1,?2,'same','turn',?3,'CodexThread',100,20,4,?4,2,'Unavailable')",params![source,id,at,output]).unwrap();
        }
        db.execute(
            "INSERT INTO usage_turns VALUES('a','same','turn',2000,400,2)",
            [],
        )
        .unwrap();
        let mut events = ActivityMap::new();
        events.insert(
            ("a".into(), "new".into()),
            Activity {
                phase: Phase::Started,
                at: now,
            },
        );
        events.insert(
            ("b".into(), "old".into()),
            Activity {
                phase: Phase::Started,
                at: now - HOUR,
            },
        );
        let result = snapshot(&db, now, events).unwrap();
        let turn = result.latest.unwrap();
        assert_eq!(
            (turn.tps, turn.first_ms, turn.last_record),
            (15., Some(400), now)
        );
        assert_eq!(result.sessions.len(), 3);
        let first = &result.sessions[1];
        assert_eq!(first.instance, "one");
        assert_eq!(first.points.len(), 1);
        assert_eq!(first.points[0].tokens, Some(134));
        assert_eq!(first.activity.as_ref().unwrap().phase, Phase::Completed);
        assert!(result.sessions[2].activity.is_none());
        assert!(
            snapshot(&db, now + HOUR, ActivityMap::new())
                .unwrap()
                .sessions
                .is_empty()
        );
    }
}
