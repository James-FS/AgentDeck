//! Read only completed Assistant settlements. Titles, prompts, tools and messages
//! are skipped by serde; only the source, event identity and counters leave here.
use crate::{
    agents::usage::valid_id,
    usage::{
        UsageError, UsageResult,
        ingest::{SourceRecord, TokenSemantics, Tokens},
    },
};
use serde::Deserialize;
use serde_json::value::RawValue;
use std::{
    collections::HashSet,
    io::{BufRead, BufReader, Read},
    path::Path,
};

#[derive(Copy, Clone)]
pub(crate) struct Artifact {
    pub version: u32,
    compressed: bool,
}

impl Artifact {
    pub fn from_path(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let raw = name.strip_suffix(".zstd");
        let stem = raw.unwrap_or(name).strip_suffix(".jsonl")?;
        let version = if stem == "session" {
            0
        } else {
            stem.strip_prefix("session.v")?.parse().ok()?
        };
        Some(Self {
            version,
            compressed: raw.is_some(),
        })
    }

    pub fn read(self, stream: impl Read) -> UsageResult<Vec<SourceRecord>> {
        if self.compressed {
            let mut decoder = zstd::stream::read::Decoder::new(stream)?;
            // Avoid an input-controlled decoder window. A session consists of
            // concatenated independent frames, not just the first (header) frame.
            decoder.window_log_max(24)?;
            records(decoder, self.version)
        } else {
            records(stream, self.version)
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    version: u32,
    cwd: Option<String>,
    seed_length: Option<u64>,
    #[serde(default)]
    is_seeded: bool,
}

#[derive(Deserialize)]
struct Event<'a> {
    #[serde(rename = "type")]
    kind: &'a str,
    seq: u64,
    time: i64,
    #[serde(borrow)]
    data: &'a RawValue,
}

#[derive(Deserialize)]
struct Settlement {
    message: Message,
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    source: Option<ModelSource>,
}
#[derive(Deserialize)]
struct ModelSource {
    model: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    input_tokens: i64,
    output_tokens: i64,
    cache_read_tokens: Option<i64>,
    cache_write_tokens: Option<i64>,
    reasoning_tokens: Option<i64>,
    total_tokens: Option<i64>,
}

impl Usage {
    fn into_tokens(self) -> UsageResult<Tokens> {
        let known = [
            Some(self.input_tokens),
            Some(self.output_tokens),
            self.cache_read_tokens,
            self.cache_write_tokens,
        ]
        .into_iter()
        .flatten()
        .try_fold(
            0_i64,
            |sum, n| if n < 0 { None } else { sum.checked_add(n) },
        )
        .ok_or(UsageError::InvalidRecord)?;
        if self
            .reasoning_tokens
            .is_some_and(|n| !(0..=self.output_tokens).contains(&n))
            || self.total_tokens.is_some_and(|n| {
                n < known
                    || (self.cache_read_tokens.is_some()
                        && self.cache_write_tokens.is_some()
                        && n != known)
            })
        {
            return Err(UsageError::InvalidRecord);
        }
        Ok(Tokens {
            input_uncached: Some(self.input_tokens),
            cache_read: self.cache_read_tokens,
            cache_write: self.cache_write_tokens,
            output_total: Some(self.output_tokens),
            reasoning: self.reasoning_tokens,
        })
    }
}

fn json<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> UsageResult<T> {
    serde_json::from_slice(bytes).map_err(|_| UsageError::InvalidRecord)
}

fn records(stream: impl Read, version: u32) -> UsageResult<Vec<SourceRecord>> {
    const MAX_LINE: u64 = 8 * 1024 * 1024;
    const MAX_PLAIN: u64 = 128 * 1024 * 1024;
    let mut lines = BufReader::new(stream.take(MAX_PLAIN + 1));
    let mut line = Vec::new();
    let mut used = 0;
    let mut next = |line: &mut Vec<u8>| -> UsageResult<bool> {
        line.clear();
        used += (&mut lines).take(MAX_LINE + 1).read_until(b'\n', line)? as u64;
        if used > MAX_PLAIN
            || line.len() as u64 > MAX_LINE
            || (!line.is_empty() && !line.ends_with(b"\n"))
        {
            return Err(UsageError::InvalidRecord);
        }
        Ok(!line.is_empty())
    };
    next(&mut line)?;
    let header: Header = json(&line)?;
    if header.kind != "session" || header.version != version || valid_id(&header.id).is_none() {
        return Err(UsageError::InvalidRecord);
    }
    let project = header.cwd.map(std::sync::Arc::<str>::from);
    let mut pending_seed = header.is_seeded && header.seed_length.is_none();
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    while next(&mut line)? {
        let e: Event = json(&line)?;
        if e.kind == "session/end-seed" && header.is_seeded {
            #[derive(Deserialize)]
            struct Marker {
                inherited: Option<bool>,
            }
            let marker: Marker = json(e.data.get().as_bytes())?;
            if marker.inherited == Some(true) {
                // Nested forks may have several markers. Only the last inherited
                // cut is authoritative. Keep the identities to ignore replays.
                rows.clear();
                pending_seed = false;
            }
            continue;
        }
        if e.kind != "assistant/message" {
            continue;
        }
        let data: Settlement = json(e.data.get().as_bytes())?;
        let Some(usage) = data.usage else { continue };
        let key = match data.message.id {
            Some(id) => format!(
                "message:{}",
                valid_id(&id).ok_or(UsageError::InvalidRecord)?
            ),
            None => format!("seq:{}", e.seq),
        };
        if !seen.insert(key.clone()) || header.seed_length.is_some_and(|end| e.seq < end) {
            continue;
        }
        if !(0..=253_402_300_799_999).contains(&e.time) {
            return Err(UsageError::InvalidRecord);
        }
        rows.push(SourceRecord {
            record_key: serde_json::json!([header.id, "dsh", key]).to_string(),
            legacy_key: None,
            session_id: header.id.clone(),
            occurred_at_ms: e.time,
            model: data
                .message
                .source
                .and_then(|m| m.model)
                .filter(|model| valid_id(model).is_some()),
            project_id: project.clone(),
            account_id: None,
            semantics: TokenSemantics::HarnessSplit,
            delta: Some(usage.into_tokens()?),
            snapshot: None,
            request_duration_ms: None,
            ttft_ms: None,
            generation_ms: None,
        });
    }
    if pending_seed {
        return Err(UsageError::InvalidRecord);
    }
    Ok(rows)
}
