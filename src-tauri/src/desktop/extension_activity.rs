//! Aggregate only: session keys stay inside the host and are never sent to extensions.
use super::{Activity, Desktop, DesktopError, now};
use crate::usage::live::{ActivityMap, HOUR, Phase};
use rusqlite::{Connection, OpenFlags, params};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ActivitySummary {
    #[specta(type = f64)]
    as_of_ms: i64,
    local_day: String,
    today: TodayTokens,
    collection: ActivityCollection,
    task: ActivityTask,
    #[specta(type = Option<f64>)]
    last_completed_at_ms: Option<i64>,
    #[specta(type = f64)]
    pub next_change_ms: i64,
}

#[derive(Serialize, Type)]
#[serde(tag = "state", rename_all = "lowercase")]
enum TodayTokens {
    Known {
        #[specta(type = f64)]
        tokens: i64,
    },
    Empty,
    Unavailable,
}

#[derive(Serialize, Type, PartialEq)]
#[serde(rename_all = "lowercase")]
enum ActivityCollection {
    Ready,
    Paused,
    Unavailable,
}

impl ActivityCollection {
    fn from_activity(a: &Activity) -> Self {
        if a.error.is_some() || a.refresh_error().is_some() {
            Self::Unavailable
        } else if a.paused {
            Self::Paused
        } else {
            Self::Ready
        }
    }
}

#[derive(Serialize, Type, PartialEq)]
#[serde(rename_all = "lowercase")]
enum ActivityTask {
    Active,
    Unconfirmed,
    Quiet,
}

pub(crate) fn summary(app: &AppHandle) -> Result<ActivitySummary, DesktopError> {
    let desktop = app.state::<Desktop>();
    let db = Connection::open_with_flags(
        desktop.dir.join("skills.db"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    let (as_of, collection, events) = {
        let a = desktop.activity.lock().unwrap();
        (now(), ActivityCollection::from_activity(&a), a.live.clone())
    };
    snapshot(&db, as_of, collection, &events)
}

fn snapshot(
    db: &Connection,
    as_of: i64,
    collection: ActivityCollection,
    events: &ActivityMap,
) -> Result<ActivitySummary, DesktopError> {
    let tx = db.unchecked_transaction()?;
    // As in the overview, resolve each midnight separately across clock changes.
    let (local_day, start, end): (String, i64, i64) = tx.query_row(
        "SELECT date(?1/1000,'unixepoch','localtime'),
                unixepoch(?1/1000,'unixepoch','localtime','start of day','utc')*1000,
                unixepoch(?1/1000,'unixepoch','localtime','start of day','+1 day','utc')*1000",
        [as_of],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;
    let today = tx.query_row(
        "SELECT count(*),
                sum(coalesce(input_uncached,0)+coalesce(cache_read,0)+coalesce(cache_write,0)+coalesce(output_total,0))
                FILTER (WHERE coalesce(input_uncached,cache_read,cache_write,output_total) IS NOT NULL)
         FROM usage_records WHERE occurred_at_ms >= ?1 AND occurred_at_ms < ?2",
        [start, end],
        |r| {
            Ok(match (r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?) {
                (0, _) => TodayTokens::Empty,
                (_, Some(tokens)) => TodayTokens::Known { tokens },
                (_, None) => TodayTokens::Unavailable,
            })
        },
    )?;
    let mut result = ActivitySummary {
        as_of_ms: as_of,
        local_day,
        today,
        collection,
        task: ActivityTask::Quiet,
        last_completed_at_ms: None,
        next_change_ms: end,
    };
    if result.collection == ActivityCollection::Ready {
        // Only explicitly started sessions can stay active via a newer usage point.
        // The (source_key, session_id, occurred_at_ms) index gives one seek per start.
        let mut latest = tx.prepare(
            "SELECT max(occurred_at_ms) FROM usage_records WHERE source_key=?1 AND session_id=?2
                AND occurred_at_ms > ?3 AND occurred_at_ms <= ?4",
        )?;
        let mut last_abort = None;
        for ((source, session), event) in events {
            if event.at <= as_of - HOUR || event.at > as_of {
                continue;
            }
            let expires = event.at + HOUR;
            match event.phase {
                Phase::Aborted => last_abort = last_abort.max(Some(event.at)),
                Phase::Completed => {
                    result.last_completed_at_ms = result.last_completed_at_ms.max(Some(event.at));
                }
                Phase::Started => {
                    let recent: Option<i64> = latest
                        .query_row(params![source, session, event.at, as_of], |r| r.get(0))?;
                    let until = recent.unwrap_or(event.at) + 60_000;
                    if until > as_of {
                        result.task = ActivityTask::Active;
                        result.next_change_ms = result.next_change_ms.min(until);
                    } else if result.task == ActivityTask::Quiet {
                        result.task = ActivityTask::Unconfirmed;
                    }
                }
            }
            result.next_change_ms = result.next_change_ms.min(expires);
        }
        // Multiple sessions may finish in one collection batch. Report a
        // completion only when the final terminal event was unambiguously one.
        if last_abort >= result.last_completed_at_ms {
            result.last_completed_at_ms = None;
        }
    }
    tx.commit()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn fixture() -> (Connection, i64) {
        let db = crate::storage::open(std::path::Path::new(":memory:")).unwrap();
        db.execute_batch("INSERT INTO usage_sources VALUES ('alpha','one'),('beta','two')")
            .unwrap();
        let noon = db
            .query_row("SELECT unixepoch('2026-01-15 12:00','utc')*1000", [], |r| {
                r.get(0)
            })
            .unwrap();
        (db, noon)
    }

    fn read(db: &Connection, at: i64, events: &ActivityMap) -> Value {
        serde_json::to_value(snapshot(db, at, ActivityCollection::Ready, events).unwrap()).unwrap()
    }

    #[test]
    fn today_preserves_missing_zero_and_four_counters_and_omits_identifiers() {
        let (db, noon) = fixture();
        let events = ActivityMap::new();
        let midnight: i64 = db
            .query_row("SELECT unixepoch('2026-01-16','utc')*1000", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(
            read(&db, noon, &events),
            json!({
                "asOfMs":noon, "localDay":"2026-01-15", "today":{"state":"empty"},
                "collection":"ready", "task":"quiet", "lastCompletedAtMs":null, "nextChangeMs":midnight
            })
        );
        db.execute("INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,semantics,speed_quality,reasoning)
                    VALUES('alpha','1','private',?1,'CodexThread','Unavailable',77)",
                    [noon]).unwrap();
        assert_eq!(
            read(&db, noon, &events)["today"],
            json!({"state":"unavailable"})
        );
        db.execute("UPDATE usage_records SET output_total=0", [])
            .unwrap();
        assert_eq!(
            read(&db, noon, &events)["today"],
            json!({"state":"known","tokens":0})
        );
        for (at, output) in [(midnight - 1, 4), (midnight, 9)] {
            db.execute("INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,semantics,speed_quality,
                        input_uncached,cache_read,cache_write,output_total,reasoning,project_id,model,account_id)
                        VALUES('alpha',?1,'private',?1,'CodexThread','Unavailable',10,3,2,?2,2,'project','model','account')",
                        [at, output]).unwrap();
        }
        let row = read(&db, midnight - 1, &events);
        assert_eq!(
            row,
            json!({
                "asOfMs":midnight-1, "localDay":"2026-01-15", "today":{"state":"known","tokens":19},
                "collection":"ready", "task":"quiet", "lastCompletedAtMs":null, "nextChangeMs":midnight
            })
        );
        assert_eq!(read(&db, midnight, &events)["today"]["tokens"], 24);
    }

    #[test]
    fn tasks_require_events_and_expire_even_without_a_new_record() {
        let (db, noon) = fixture();
        let event = |phase, at| crate::usage::live::Activity { phase, at };
        let key = ("alpha".to_string(), "shared".to_string());
        let mut events = ActivityMap::from([
            (key.clone(), event(Phase::Started, noon - 70_000)),
            (
                ("beta".into(), "shared".into()),
                event(Phase::Aborted, noon - 2),
            ),
            (
                ("beta".into(), "done".into()),
                event(Phase::Completed, noon - 1),
            ),
            (
                ("beta".into(), "past".into()),
                event(Phase::Started, noon - HOUR),
            ),
        ]);
        let insert = |source: &str, at: i64| {
            db.execute("INSERT INTO usage_records(source_key,record_key,session_id,occurred_at_ms,semantics,speed_quality,output_total)
                        VALUES(?1,'point','shared',?2,'CodexThread','Unavailable',13)", params![source,at]).unwrap();
        };
        insert("beta", noon);
        let row = read(&db, noon, &events);
        assert_eq!(row["task"], "unconfirmed");
        assert_eq!(row["lastCompletedAtMs"], noon - 1);
        insert("alpha", noon - 1);
        events.insert(
            ("beta".into(), "pending".into()),
            event(Phase::Started, noon - 60_000),
        );
        let active = read(&db, noon, &events);
        assert_eq!(active["task"], "active");
        assert_eq!(active["nextChangeMs"], noon + 59_999);
        assert_eq!(read(&db, noon + 59_999, &events)["task"], "unconfirmed");
        events.insert(key, event(Phase::Aborted, noon));
        assert_eq!(read(&db, noon, &events)["task"], "unconfirmed");
        let expired = read(&db, noon + HOUR, &events);
        assert_eq!(expired["task"], "quiet");
        assert_eq!(expired["lastCompletedAtMs"], Value::Null);
    }

    #[test]
    fn the_final_terminal_event_decides_a_batch_across_sessions() {
        let (db, noon) = fixture();
        let event = |phase, at| crate::usage::live::Activity { phase, at };
        let first = ("alpha".to_string(), "one".to_string());
        let second = ("beta".to_string(), "two".to_string());
        let mut events = ActivityMap::from([
            (first.clone(), event(Phase::Started, noon)),
            (second.clone(), event(Phase::Started, noon)),
        ]);
        assert_eq!(read(&db, noon, &events)["task"], "active");
        events.insert(first.clone(), event(Phase::Completed, noon + 10));
        assert_eq!(read(&db, noon + 10, &events)["task"], "active");
        for abort in [noon + 30, noon + 10] {
            events.insert(second.clone(), event(Phase::Aborted, abort));
            let row = read(&db, noon + 50, &events);
            assert_eq!(row["task"], "quiet");
            assert_eq!(row["lastCompletedAtMs"], Value::Null);
        }
        events.insert(first, event(Phase::Completed, noon + 40));
        assert_eq!(
            read(&db, noon + 50, &events)["lastCompletedAtMs"],
            noon + 40
        );
        events.insert(second, event(Phase::Completed, noon + 45));
        assert_eq!(
            read(&db, noon + 50, &events)["lastCompletedAtMs"],
            noon + 45
        );
    }

    #[test]
    fn paused_and_failed_collection_suppress_stale_activity() {
        let (db, noon) = fixture();
        let mut a = Activity {
            paused: true,
            ..Activity::default()
        };
        for (id, phase) in [("a", Phase::Started), ("b", Phase::Completed)] {
            a.live.insert(
                ("alpha".into(), id.into()),
                crate::usage::live::Activity { phase, at: noon },
            );
        }
        for (error, status) in [(None, "paused"), (Some(DesktopError::Usage), "unavailable")] {
            a.usage_failed = error.is_some();
            let row = serde_json::to_value(
                snapshot(&db, noon, ActivityCollection::from_activity(&a), &a.live).unwrap(),
            )
            .unwrap();
            assert_eq!(row["collection"], status);
            assert_eq!(row["task"], "quiet");
            assert_eq!(row["lastCompletedAtMs"], Value::Null);
        }
    }
}
