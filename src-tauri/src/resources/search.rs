use super::{Filter, Group, IndexError, Summary, checked_skill_text, list};
use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use specta::Type;

const MAX_SKILL_BYTES: u64 = 256 * 1024;
const EXCERPT_CONTEXT: usize = 36;

#[derive(Serialize, Type)]
struct SkillBodyExcerpt {
    before: String,
    matched: String,
    after: String,
}

#[derive(Serialize, Type)]
struct SkillBodyHit {
    group: Group,
    excerpt: SkillBodyExcerpt,
}

#[derive(Serialize, Type)]
pub struct SkillBodyPage {
    items: Vec<SkillBodyHit>,
    next: Option<u32>,
    checked: u32,
    skipped: u32,
}

pub fn bodies(db: &Connection, mut filter: Filter) -> Result<SkillBodyPage, IndexError> {
    let keyword = filter.keyword.trim();
    if keyword.len() > 256 || keyword.chars().take(2).count() < 2 {
        return Err(IndexError::InvalidSkillSearch);
    }
    let keyword = keyword.to_ascii_lowercase();
    filter.keyword.clear();
    let page = list(db, filter)?;
    let mut result = SkillBodyPage {
        checked: page.items.len() as u32,
        skipped: 0,
        items: vec![],
        next: page.next,
    };
    let mut stmt = db.prepare("SELECT data FROM skills WHERE id=?1")?;
    for group in page.items {
        let Some(data): Option<String> = stmt
            .query_row([&group.ids[0]], |row| row.get(0))
            .optional()?
        else {
            result.skipped += 1;
            continue;
        };
        let skill: Summary = serde_json::from_str(&data)?;
        let Some(version) = skill.version.as_deref() else {
            result.skipped += 1;
            continue;
        };
        match checked_skill_text(&skill, version, MAX_SKILL_BYTES) {
            Ok(text) => {
                if let Some(excerpt) = excerpt(markdown_body(&text), &keyword) {
                    result.items.push(SkillBodyHit { group, excerpt });
                }
            }
            Err(
                IndexError::PermissionDenied
                | IndexError::InvalidRoot
                | IndexError::InvalidConfig
                | IndexError::NotFound
                | IndexError::ReadFailed
                | IndexError::StaleSkill
                | IndexError::RestrictedPreview,
            ) => result.skipped += 1,
            Err(error) => return Err(error),
        }
    }
    Ok(result)
}

fn markdown_body(text: &str) -> &str {
    let text = text.trim_start_matches('\u{feff}');
    let mut lines = text.split_inclusive('\n');
    if let Some(first) = lines.next().filter(|line| line.trim_end() == "---") {
        let mut offset = first.len();
        for line in lines {
            offset += line.len();
            if line.trim_end() == "---" {
                return &text[offset..];
            }
        }
    }
    text
}

fn excerpt(body: &str, keyword: &str) -> Option<SkillBodyExcerpt> {
    let start = body.to_ascii_lowercase().find(keyword)?;
    let end = start + keyword.len();
    let (before, after) = (&body[..start], &body[end..]);
    let before = before.char_indices().nth_back(EXCERPT_CONTEXT).map_or_else(
        || before.to_owned(),
        |(i, ch)| format!("…{}", &before[i + ch.len_utf8()..]),
    );
    let after = after
        .char_indices()
        .nth(EXCERPT_CONTEXT)
        .map_or_else(|| after.to_owned(), |(i, _)| format!("{}…", &after[..i]));
    Some(SkillBodyExcerpt {
        before,
        matched: body[start..end].to_owned(),
        after,
    })
}
