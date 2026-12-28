use crate::{agents::usage::*, usage::ingest::*};
use serde_json::Value as V;
pub fn parse(v: &V, local: &str) -> Option<SourceRecord> {
    if v["type"] != "assistant" {
        return None;
    }
    let m = &v["message"];
    let u = &m["usage"];
    let session = id(&v["sessionId"])?;
    let key = id(&v["request_id"])
        .or_else(|| id(&v["requestId"]))
        .or_else(|| id(&m["id"]))
        .unwrap_or(local);
    let t = Tokens {
        input_uncached: count(&u["input_tokens"]),
        cache_read: count(&u["cache_read_input_tokens"]),
        cache_write: count(&u["cache_creation_input_tokens"]),
        output_total: count(&u["output_tokens"]),
        reasoning: None,
    };
    if t.input_uncached.is_none() && t.output_total.is_none() {
        return None;
    }
    let mut r = record(
        v,
        session,
        format!("{key}:{}", count(&v["attempt"]).unwrap_or(0)),
        TokenSemantics::ClaudeUncachedSplit,
        Some(t),
        None,
    )?;
    r.model = id(&m["model"]).map(String::from);
    Some(r)
}
