use crate::{agents::usage::*, usage::ingest::*};
use serde_json::Value as V;
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    sync::Arc,
};

#[derive(Default)]
pub struct Rollout {
    session: Option<String>,
    turn: Option<String>,
    model: Option<String>,
    project: Option<Arc<str>>,
}

impl Rollout {
    pub fn load(file: &mut File, offset: u64) -> io::Result<Self> {
        file.rewind()?;
        let mut line = Vec::new();
        BufReader::new(&mut *file).read_until(b'\n', &mut line)?;
        let mut state = Self::default();
        if line.ends_with(b"\n")
            && let Ok(meta) = serde_json::from_slice::<V>(&line)
            && meta["type"] == "session_meta"
        {
            state.session = id(&meta["payload"]["id"]).map(String::from);
        }
        if state.session.is_some() && offset > 0 {
            state.resume(file, offset)?;
        }
        Ok(state)
    }

    // On an incremental read the turn header can be before the cursor. Walk
    // backwards to that boundary on the same handle, keeping no transcript.
    fn resume(&mut self, file: &mut File, mut end: u64) -> io::Result<()> {
        let mut buffer = vec![0; 64 * 1024];
        let mut line = Vec::new();
        let mut reroute = None;
        while end > 0 {
            let n = end.min(buffer.len() as u64) as usize;
            end -= n as u64;
            file.seek(SeekFrom::Start(end))?;
            file.read_exact(&mut buffer[..n])?;
            for byte in buffer[..n].iter().rev() {
                if *byte != b'\n' {
                    line.push(*byte);
                    continue;
                }
                line.reverse();
                if let Ok(text) = std::str::from_utf8(&line)
                    && (text.contains("\"turn_context\"") || text.contains("\"model_reroute\""))
                    && let Ok(v) = serde_json::from_slice::<V>(&line)
                {
                    if v["type"] == "turn_context" {
                        self.observe(&v);
                        if let Some(model) = reroute {
                            self.model = Some(model)
                        }
                        return Ok(());
                    }
                    if reroute.is_none()
                        && v["type"] == "event_msg"
                        && v["payload"]["type"] == "model_reroute"
                    {
                        reroute = id(&v["payload"]["to_model"]).map(String::from)
                    }
                }
                line.clear();
            }
        }
        Ok(())
    }

    fn observe(&mut self, v: &V) {
        let p = &v["payload"];
        if v["type"] == "turn_context" {
            self.turn = id(&p["turn_id"]).map(String::from);
            self.model = id(&p["model"]).map(String::from);
            self.project = p["cwd"].as_str().map(Into::into);
        } else if v["type"] == "event_msg" && p["type"] == "model_reroute" {
            self.model = id(&p["to_model"]).map(String::from);
        }
    }
}

fn tokens(v: &V) -> Option<Tokens> {
    let input = count(&v["input_tokens"]);
    let read = count(&v["cached_input_tokens"]);
    let write = count(&v["cache_write_input_tokens"]);
    let output = count(&v["output_tokens"]);
    let reasoning = count(&v["reasoning_tokens"]).or_else(|| count(&v["reasoning_output_tokens"]));
    if (input.is_none() && output.is_none())
        || read
            .zip(input)
            .is_some_and(|(c, i)| c > i || write.is_some_and(|w| w > i - c))
        || reasoning.zip(output).is_some_and(|(r, o)| r > o)
    {
        return None;
    }
    Some(Tokens {
        input_uncached: input.zip(read).map(|(i, c)| i - c - write.unwrap_or(0)),
        cache_read: read,
        output_total: output,
        reasoning,
        cache_write: write,
    })
}
pub fn parse(v: &V, local: &str, rollout: &mut Rollout) -> Option<SourceRecord> {
    rollout.observe(v);
    let (kind, p) = match v["type"].as_str()? {
        "event_msg" => (v["payload"]["type"].as_str()?, &v["payload"]),
        "token_usage_record" if v["payload"].is_object() => ("token_usage_record", &v["payload"]),
        kind => (kind, v),
    };
    let session = match p.get("thread_id").or_else(|| v.get("session_id")) {
        Some(value) => id(value)?,
        None if v["type"] == "event_msg" => rollout.session.as_deref()?,
        None => return None,
    };
    let response = id(&p["response_id"]);
    let turn = id(&p["turn_id"]);
    let key = response.or(turn).unwrap_or(local);
    let thread_counters = v["type"] == "event_msg" || p.get("thread_token_usage").is_some();
    let (delta, snapshot) = match kind {
        "token_usage_record" if p.get("thread_token_usage").is_some() => (
            Some(tokens(&p["usage"])?),
            Some(tokens(&p["thread_token_usage"])?),
        ),
        "token_usage_record" => (Some(tokens(&p["usage"])?), tokens(&p["total_token_usage"])),
        // last_token_usage is a mirror, never an independent response.
        "token_count" => (None, Some(tokens(&p["info"]["total_token_usage"])?)),
        _ => return None,
    };
    let mut record = record(
        v,
        session,
        key.into(),
        if thread_counters {
            TokenSemantics::CodexThread
        } else {
            TokenSemantics::CodexDeltaOrSnapshot
        },
        delta,
        snapshot,
    )?;
    let same_turn = rollout.session.as_deref() == Some(session)
        && turn.is_none_or(|t| rollout.turn.as_deref() == Some(t));
    if let Some(model) = id(&p["model"]) {
        record.model = Some(model.to_owned());
    }
    if same_turn {
        if record.model.is_none() {
            record.model = rollout.model.clone()
        }
        if record.project_id.is_none() {
            record.project_id = rollout.project.clone()
        }
    }
    if delta.is_none() && response.is_none() {
        // Atomic file replacement changes the physical file ID. Prefer the
        // stable observation identity, preserving earlier keys on a rebuild.
        let identity = snapshot.map(Tokens::codex_unsplit);
        let key = serde_json::json!([session, "snapshot", turn, record.occurred_at_ms, identity]);
        record.legacy_key = Some(std::mem::replace(&mut record.record_key, key.to_string()));
    }
    Some(record)
}

pub fn activity(v: &V, rollout: &Rollout) -> Option<(String, crate::usage::live::Activity)> {
    use crate::usage::live::{Activity, Phase};
    if v["type"] != "event_msg" {
        return None;
    }
    let phase = match v["payload"]["type"].as_str()? {
        "task_started" => Phase::Started,
        "task_complete" => Phase::Completed,
        "turn_aborted" => Phase::Aborted,
        _ => return None,
    };
    Some((
        rollout.session.clone()?,
        Activity {
            phase,
            at: time(&v["timestamp"])?,
        },
    ))
}

pub fn turn_event(
    v: &V,
    rollout: &Rollout,
    record: Option<&SourceRecord>,
) -> Option<crate::usage::turns::Event> {
    use crate::usage::turns::Event;
    let p = &v["payload"];
    let session = rollout.session.as_deref()?;
    let turn = id(&p["turn_id"])?;
    match v["type"].as_str()? {
        "token_usage_record" if id(&p["thread_id"]) == Some(session) => {
            let record = record?;
            id(&p["response_id"])?;
            Some(Event::Response {
                record: record.record_key.clone(),
                timestamp: record.occurred_at_ms,
                turn: turn.into(),
                cumulative: count(&p["turn_token_usage"]["output_tokens"])?,
            })
        }
        "event_msg" if p["type"] == "task_complete" => {
            let duration = count(&p["duration_ms"]).filter(|ms| *ms > 0)?;
            Some(Event::Complete {
                session: session.into(),
                turn: turn.into(),
                duration,
                first: count(&p["time_to_first_token_ms"]).filter(|ms| *ms <= duration),
            })
        }
        _ => None,
    }
}

pub fn quota(v: &V) -> Option<crate::quota::Snapshot> {
    use crate::quota::{QuotaSource, QuotaWindow, Snapshot};
    let p = &v["payload"];
    let limits = &p["rate_limits"];
    if v["type"] != "event_msg" || p["type"] != "token_count" || limits["limit_id"] != "codex" {
        return None;
    }
    // Rollout rate-limit windows describe the service observation, not context-window tokens.
    const LAST_MS: i64 = 253_402_300_799_999;
    let observed = time(&v["timestamp"]).filter(|time| *time <= LAST_MS)?;
    let mut windows = vec![];
    for name in ["primary", "secondary"] {
        let window = &limits[name];
        if window.is_null() {
            continue;
        }
        let used_ratio = window["used_percent"]
            .as_f64()
            .filter(|n| (0.0..=100.0).contains(n))?
            / 100.0;
        let period_ms = count(&window["window_minutes"])?
            .checked_mul(60_000)
            .filter(|n| *n > 0)?;
        let reset_at_ms = count(&window["resets_at"])?
            .checked_mul(1_000)
            .filter(|time| (observed..=LAST_MS).contains(time))?;
        windows.push(QuotaWindow {
            used_ratio: Some(used_ratio),
            period_ms: Some(period_ms),
            reset_at_ms: Some(reset_at_ms),
            ..Default::default()
        });
    }
    let expires = windows
        .iter()
        .filter_map(|window| window.reset_at_ms)
        .min()?;
    Some(Snapshot {
        source: QuotaSource::Local,
        windows,
        fetched_at_ms: observed,
        expires_at_ms: Some(expires),
    })
}
