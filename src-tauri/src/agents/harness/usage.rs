//! Legacy response JSONL. Native session event streams are decoded in session.rs.
use crate::{agents::usage::*, usage::ingest::*};
use serde_json::Value as V;
pub fn parse(v: &V, local: &str) -> Option<SourceRecord> {
    if v["type"] != "response" {
        return None;
    }
    let session = id(&v["session_id"])?;
    let key = id(&v["response_id"])
        .or_else(|| id(&v["request_id"]))
        .unwrap_or(local);
    let u = &v["usage"];
    let prompt = count(&u["prompt_tokens"])?;
    let hit = count(&u["prompt_cache_hit_tokens"]);
    let miss = count(&u["prompt_cache_miss_tokens"]);
    let output = count(&u["completion_tokens"]);
    let reasoning = count(&u["completion_tokens_details"]["reasoning_tokens"])
        .or_else(|| count(&u["reasoning_tokens"]));
    if hit.is_some_and(|n| n > prompt)
        || miss.is_some_and(|n| n > prompt)
        || hit
            .zip(miss)
            .is_some_and(|(h, m)| h.checked_add(m) != Some(prompt))
        || reasoning.zip(output).is_some_and(|(r, o)| r > o)
    {
        return None;
    }
    let t = Tokens {
        input_uncached: miss.or_else(|| hit.map(|n| prompt - n)),
        cache_read: hit.or_else(|| miss.map(|n| prompt - n)),
        cache_write: None,
        output_total: output,
        reasoning,
    };
    record(
        v,
        session,
        format!("{key}:{}", count(&v["seq"]).unwrap_or(0)),
        TokenSemantics::DeepSeekInclusivePrompt,
        Some(t),
        None,
    )
}
