//! WorkBuddy and WorkBuddy AI. Deserialize metering fields only, never message bodies.
use super::usage::{time, valid_id};
use crate::{
    resources::digest,
    usage::{UsageError, UsageResult, ingest::*},
};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const CN: &str = "workbuddy:cn";
pub const AI: &str = "workbuddy:ai";

/// The other two counters in session_usage describe context occupancy.
/// Only credit_json contains charges. A copied billing key is counted once.
pub fn credits(db: &rusqlite::Connection) -> UsageResult<Option<f64>> {
    let table: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_list
         WHERE schema='main' AND type='table' AND name='session_usage')",
        [],
        |r| r.get(0),
    )?;
    if !table {
        return Err(UsageError::UnsupportedLayout);
    }
    let mut stmt = db
        .prepare("SELECT credit_json FROM session_usage WHERE credit_json IS NOT NULL")
        .map_err(|_| UsageError::UnsupportedLayout)?;
    let mut rows = stmt.query([])?;
    let mut charges = std::collections::BTreeMap::new();
    while let Some(row) = rows.next()? {
        let json = row
            .get_ref(0)?
            .as_str()
            .map_err(|_| UsageError::InvalidRecord)?;
        let items: std::collections::BTreeMap<String, f64> =
            serde_json::from_str(json).map_err(|_| UsageError::InvalidRecord)?;
        for (key, amount) in items {
            if key.is_empty()
                || amount < 0.0
                || charges.insert(key, amount).is_some_and(|old| old != amount)
            {
                return Err(UsageError::InvalidRecord);
            }
        }
    }
    if charges.is_empty() {
        return Ok(None);
    }
    let sum: f64 = charges.values().sum();
    if !sum.is_finite() {
        return Err(UsageError::InvalidRecord);
    }
    Ok(Some(sum))
}

pub fn roots(home: &Path) -> [(&'static str, PathBuf); 2] {
    [
        (CN, home.join(".workbuddy")),
        (AI, home.join(".workbuddy-ai")),
    ]
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    #[serde(rename = "type")]
    kind: String,
    role: Option<String>,
    session_id: Option<String>,
    timestamp: Option<Value>,
    cwd: Option<String>,
    forked_from: Option<serde::de::IgnoredAny>,
    message: Option<Message>,
    provider_data: Option<Provider>,
}

#[derive(Deserialize)]
struct Message {
    usage: Option<MessageUsage>,
}

#[derive(Deserialize)]
struct MessageUsage {
    input_tokens: i64,
    output_tokens: i64,
    total_tokens: Option<i64>,
    cache_read_input_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Provider {
    message_id: Option<String>,
    model: Option<String>,
    request_model_id: Option<String>,
    usage: Option<Usage>,
    raw_usage: Option<RawUsage>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Usage {
    input_tokens: i64,
    output_tokens: i64,
    total_tokens: Option<i64>,
    input_tokens_details: Option<Vec<InputDetails>>,
    output_tokens_details: Option<Vec<OutputDetails>>,
    #[serde(rename = "request_id")]
    request_id: Option<String>,
}

#[derive(Deserialize)]
struct InputDetails {
    cached_tokens: Option<i64>,
}
#[derive(Deserialize)]
struct OutputDetails {
    reasoning_tokens: Option<i64>,
}
#[derive(Deserialize)]
struct RawUsage {
    request_id: Option<String>,
    prompt_tokens: Option<i64>,
    completion_tokens: Option<i64>,
    total_tokens: Option<i64>,
    prompt_cache_hit_tokens: Option<i64>,
    prompt_cache_write_tokens: Option<i64>,
    cache_read_input_tokens: Option<i64>,
    cache_creation_input_tokens: Option<i64>,
    completion_thinking_tokens: Option<i64>,
    completion_tokens_details: Option<OutputDetails>,
}

impl Provider {
    fn counters(&self, message: Option<&MessageUsage>) -> UsageResult<Tokens> {
        let raw = self.raw_usage.as_ref();
        // These are projections of a single call, not additive sources.
        let (input, output, total, read, reasoning) = if let Some(u) = &self.usage {
            let cached = u
                .input_tokens_details
                .iter()
                .flatten()
                .find_map(|d| d.cached_tokens);
            let reasoning = u
                .output_tokens_details
                .iter()
                .flatten()
                .find_map(|d| d.reasoning_tokens);
            (
                u.input_tokens,
                u.output_tokens,
                u.total_tokens,
                cached,
                reasoning,
            )
        } else if let Some(u) = message {
            (
                u.input_tokens,
                u.output_tokens,
                u.total_tokens,
                u.cache_read_input_tokens,
                None,
            )
        } else {
            let raw = raw.ok_or(UsageError::InvalidRecord)?;
            (
                raw.prompt_tokens.ok_or(UsageError::InvalidRecord)?,
                raw.completion_tokens.ok_or(UsageError::InvalidRecord)?,
                raw.total_tokens,
                None,
                None,
            )
        };
        let read = read
            .or_else(|| message?.cache_read_input_tokens)
            .or_else(|| raw.and_then(|r| r.prompt_cache_hit_tokens.or(r.cache_read_input_tokens)));
        let write = message
            .and_then(|m| m.cache_creation_input_tokens)
            .or_else(|| {
                raw.and_then(|r| {
                    r.prompt_cache_write_tokens
                        .or(r.cache_creation_input_tokens)
                })
            });
        let reasoning = reasoning
            .or_else(|| raw?.completion_tokens_details.as_ref()?.reasoning_tokens)
            .or_else(|| raw?.completion_thinking_tokens);
        let hit = read.unwrap_or(0);
        let created = write.unwrap_or(0);
        if input < 0
            || output < 0
            || hit < 0
            || hit > input
            || created < 0
            || created > input - hit
            || reasoning.is_some_and(|n| n < 0 || n > output)
            || total.is_some_and(|n| input.checked_add(output) != Some(n))
        {
            return Err(UsageError::InvalidRecord);
        }
        Ok(Tokens {
            input_uncached: Some(input - hit - created),
            output_total: Some(output),
            cache_read: read,
            cache_write: write,
            reasoning,
        })
    }
}

pub fn parse(line: &[u8]) -> UsageResult<Option<SourceRecord>> {
    let event: Entry = serde_json::from_slice(line).map_err(|_| UsageError::InvalidRecord)?;
    if event.forked_from.is_some()
        || event.role.as_deref() == Some("user")
        || !matches!(event.kind.as_str(), "message" | "function_call")
    {
        return Ok(None);
    }
    let Some(provider) = event.provider_data else {
        return Ok(None);
    };
    let message = event.message.as_ref().and_then(|m| m.usage.as_ref());
    if provider.usage.is_none() && provider.raw_usage.is_none() && message.is_none() {
        return Ok(None);
    }
    // A tool invocation and the visible assistant message can mirror one response.
    let key = provider
        .message_id
        .as_deref()
        .or_else(|| provider.usage.as_ref()?.request_id.as_deref())
        .or_else(|| provider.raw_usage.as_ref()?.request_id.as_deref())
        .filter(|id| !id.is_empty())
        .ok_or(UsageError::InvalidRecord)?;
    let session = event
        .session_id
        .as_deref()
        .and_then(valid_id)
        .ok_or(UsageError::InvalidRecord)?;
    let at = event
        .timestamp
        .as_ref()
        .and_then(time)
        .filter(|t| *t > 0)
        .ok_or(UsageError::InvalidRecord)?;
    let model = provider
        .model
        .as_deref()
        .or(provider.request_model_id.as_deref())
        .and_then(valid_id)
        .filter(|name| *name != "auto")
        .map(str::to_owned);
    Ok(Some(SourceRecord {
        record_key: digest(key.as_bytes()),
        legacy_key: None,
        session_id: session.to_owned(),
        occurred_at_ms: at,
        model,
        project_id: event.cwd.map(Into::into),
        account_id: None,
        semantics: TokenSemantics::WorkBuddyInclusiveInput,
        delta: Some(provider.counters(message)?),
        snapshot: None,
        request_duration_ms: None,
        ttft_ms: None,
        generation_ms: None,
    }))
}
