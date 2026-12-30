use super::*;

// Turn timing and request timing are different observations. A completion
// can arrive in a later scan, so persist the association with each response.
pub enum Event {
    Response {
        record: String,
        timestamp: i64,
        turn: String,
        cumulative: i64,
    },
    Complete {
        session: String,
        turn: String,
        duration: i64,
        first: Option<i64>,
    },
}

pub(super) fn store(db: &Connection, source: &str, events: Vec<Event>) -> UsageResult<bool> {
    if events.is_empty() {
        return Ok(false);
    }
    let mut link = db.prepare(
        "UPDATE usage_records SET turn_id=?1, turn_output=?2
         WHERE source_key=?3 AND record_key=?4 AND occurred_at_ms=?5
           AND semantics IN ('CodexThread','CodexDeltaOrSnapshot') AND (turn_id IS NULL OR turn_id=?1)")?;
    let mut complete = db.prepare(
        "INSERT INTO usage_turns(source_key,session_id,turn_id,duration_ms,first_ms,records)
         SELECT ?1,?2,?3,?4,?5,count(*) FROM usage_records
         WHERE source_key=?1 AND session_id=?2 AND turn_id=?3
         HAVING count(*)=count(output_total) AND sum(output_total)=max(turn_output)
         ON CONFLICT(source_key,session_id,turn_id) DO NOTHING",
    )?;
    // A cleared or unrecognized response must not shorten the denominator
    // on a rebuild, even if the missing response was the last in the turn.
    let mut incomplete = std::collections::HashSet::new();
    let mut changed = false;
    for event in events {
        match event {
            Event::Response {
                record,
                timestamp,
                turn,
                cumulative,
            } => {
                if link.execute(params![turn, cumulative, source, record, timestamp])? == 0 {
                    incomplete.insert(turn);
                } else {
                    changed = true;
                }
            }
            Event::Complete {
                session,
                turn,
                duration,
                first,
            } => {
                if !incomplete.contains(&turn) {
                    changed |=
                        complete.execute(params![source, session, turn, duration, first])? > 0;
                }
            }
        }
    }
    Ok(changed)
}
