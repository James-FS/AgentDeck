//! Compare indexed Skills, installed packages or redacted MCP projections. No caller-supplied paths.
use super::{Connection, IndexError, OptionalExtension, Path, Serialize, Type, agents};

#[derive(Debug, Clone, Copy, Serialize, Type)]
pub enum CompareSide {
    Left,
    Right,
}

#[derive(Debug, Serialize, Type)]
pub enum CompareError {
    SameResource,
    UnsupportedKind(CompareSide),
    Source {
        side: CompareSide,
        kind: IndexError,
    },
    Changed {
        side: CompareSide,
        indexed_version: String,
        current_version: String,
    },
    Replaced(CompareSide),
    InvalidText(CompareSide),
    TooManyLines,
    Index(IndexError),
}

#[derive(Serialize, Type)]
pub struct CopyVersion {
    id: String,
    indexed_version: String,
    current_version: String,
}

/// One-based line positions. Empty text on one side represents insertion/deletion.
/// Line endings are part of the change, including a missing final newline.
#[derive(Serialize, Type)]
pub struct LineChange {
    left_line: u32,
    right_line: u32,
    pub(super) removed: String,
    pub(super) added: String,
}

#[derive(Serialize, Type)]
pub struct Comparison {
    left: CopyVersion,
    right: CopyVersion,
    changes: Vec<LineChange>,
}

fn read_skill(
    db: &Connection,
    id: &str,
    side: CompareSide,
) -> Result<(CopyVersion, String), CompareError> {
    let source = |kind| CompareError::Source { side, kind };
    let row = db
        .query_row(
            "SELECT data->>'kind',data->>'path',data->>'version' FROM (
            SELECT data FROM skills WHERE id=?1
            UNION ALL SELECT data FROM local_entries WHERE resource=?1 AND data->>'kind'='Skill'
         ) LIMIT 1",
            [id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|e| CompareError::Index(e.into()))?
        .ok_or_else(|| source(IndexError::NotFound))?;
    if row.0 != "Skill" {
        return Err(CompareError::UnsupportedKind(side));
    }
    let indexed_version = row.2.ok_or_else(|| source(IndexError::NotFound))?;
    let file = agents::read_skill_file(Path::new(&row.1)).map_err(source)?;
    if file.id != id {
        return Err(CompareError::Replaced(side));
    }
    if file.version != indexed_version {
        return Err(CompareError::Changed {
            side,
            indexed_version,
            current_version: file.version,
        });
    }
    let text = String::from_utf8(file.bytes).map_err(|_| CompareError::InvalidText(side))?;
    Ok((
        CopyVersion {
            id: id.to_owned(),
            indexed_version,
            current_version: file.version,
        },
        text,
    ))
}

pub fn compare(db: &Connection, left_id: &str, right_id: &str) -> Result<Comparison, CompareError> {
    if left_id == right_id {
        return Err(CompareError::SameResource);
    }
    let tx = db
        .unchecked_transaction()
        .map_err(|e| CompareError::Index(e.into()))?;
    let kind = |id: &str, side| -> Result<String, CompareError> {
        tx.query_row("SELECT data->>'kind' FROM skills WHERE id=?1 UNION ALL SELECT data->>'kind' FROM local_entries WHERE resource=?1 LIMIT 1",[id],|r|r.get(0))
        .optional().map_err(|e|CompareError::Index(e.into()))?
        .ok_or(CompareError::Source{side,kind:IndexError::NotFound})
    };
    let left_kind = kind(left_id, CompareSide::Left)?;
    if left_kind == "Catalog" {
        return Err(CompareError::UnsupportedKind(CompareSide::Left));
    }
    if kind(right_id, CompareSide::Right)? != left_kind {
        return Err(CompareError::UnsupportedKind(CompareSide::Right));
    }
    let read = |id: &str, side| {
        let (indexed, current, private) = super::inventory::comparison::projections(&tx, id)
            .map_err(|kind| CompareError::Source { side, kind })?;
        let indexed_version = super::digest(indexed.as_bytes());
        let current_version = super::digest(current.as_bytes());
        if indexed != current {
            return Err(CompareError::Changed {
                side,
                indexed_version,
                current_version,
            });
        }
        Ok((
            CopyVersion {
                id: id.into(),
                indexed_version,
                current_version,
            },
            current,
            private,
        ))
    };
    let ((left, a), (right, b)) = if left_kind == "Skill" {
        (
            read_skill(&tx, left_id, CompareSide::Left)?,
            read_skill(&tx, right_id, CompareSide::Right)?,
        )
    } else {
        let (left, mut a, x) = read(left_id, CompareSide::Left)?;
        let (right, mut b, y) = read(right_id, CompareSide::Right)?;
        x.mark_changes(&y, &mut a, &mut b)
            .map_err(CompareError::Index)?;
        ((left, a), (right, b))
    };
    tx.commit().map_err(|e| CompareError::Index(e.into()))?;
    Ok(Comparison {
        left,
        right,
        changes: changes(&a, &b)?,
    })
}

// Linear, lossless line spans. Trim the common suffix before aligning equal-length
// runs. Unequal spans are a single replacement, without a quadratic edit matrix.
pub(super) fn changes(a: &str, b: &str) -> Result<Vec<LineChange>, CompareError> {
    let a: Vec<_> = a.split_inclusive('\n').collect();
    let b: Vec<_> = b.split_inclusive('\n').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < a.len() || i < b.len() {
        if a.get(i) == b.get(i) {
            i += 1;
            continue;
        }
        let line = u32::try_from(i + 1).map_err(|_| CompareError::TooManyLines)?;
        let start = i;
        let (end_a, end_b) = if a.len() == b.len() {
            while i < a.len() && a[i] != b[i] {
                i += 1;
            }
            (i, i)
        } else {
            let equal = a[i..]
                .iter()
                .rev()
                .zip(b[i..].iter().rev())
                .take_while(|(x, y)| x == y)
                .count();
            i = a.len().max(b.len());
            (a.len() - equal, b.len() - equal)
        };
        out.push(LineChange {
            left_line: line,
            right_line: line,
            removed: a[start..end_a].concat(),
            added: b[start..end_b].concat(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resources::{self, Filter};
    use std::fs;

    #[test]
    fn compare_resources_preserves_line_boundaries() {
        for (a, b, line, removed, added) in [
            ("x\nz\n", "x\ny\nz\n", 2, "", "y\n"),
            ("x\ny\nz\n", "x\nz\n", 2, "y\n", ""),
            ("甲\r\n乙", "甲\n乙", 1, "甲\r\n", "甲\n"),
            ("a\n", "a", 1, "a\n", "a"),
            ("", "新", 1, "", "新"),
        ] {
            let diff = changes(a, b).unwrap();
            assert_eq!(diff.len(), 1);
            assert_eq!((diff[0].left_line, diff[0].right_line), (line, line));
            assert!(diff[0].removed == removed && diff[0].added == added);
        }
        let diff = changes("a\nb\nc", "A\nb\nC").unwrap();
        assert_eq!(diff.len(), 2);
        assert_eq!(diff[1].left_line, 3);
    }

    #[test]
    fn compare_resources_resolves_real_copies_and_detects_stale_files() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let root = home.join(".codex");
        let db_file = home.join("skills.db");
        let original = "---\nname: sample\ndescription: fixture\n---\nBODY_SENTINEL\n";
        let other = original.replace("BODY_SENTINEL", "OTHER_CONTENT");
        let make = |name: &str, body: &str| {
            let dir = root.join("skills").join(name);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join("SKILL.md");
            fs::write(&path, body).unwrap();
            path
        };
        let a = make("first", original);
        let b = make("second", original);
        let c = make("third", &other);
        let alias = root.join("skills/alias");
        fs::create_dir_all(&alias).unwrap();
        fs::hard_link(&a, alias.join("SKILL.md")).unwrap();
        fs::write(
            root.join("config.toml"),
            "[mcp_servers.fixture]\ncommand='NEVER_EXECUTE'",
        )
        .unwrap();
        let mut db = crate::storage::open(&db_file).unwrap();
        let clients = resources::initialize(&mut db, home.into(), None).unwrap();
        let page = resources::list(&db, Filter::default()).unwrap();
        assert_eq!(page.items.len(), 2);
        let id = |path: &Path| agents::read_skill_file(path).unwrap().id;
        let (left, copy, right) = (id(&a), id(&b), id(&c));
        assert!(
            page.items
                .iter()
                .any(|g| g.ids.len() == 2 && g.ids.contains(&left) && g.ids.contains(&copy))
        );
        assert_eq!(resources::detail(&db, &left).unwrap().bindings.len(), 2);
        let count = db.total_changes();
        let before = a.metadata().unwrap().modified().unwrap();
        let result = compare(&db, &left, &right).unwrap();
        assert_eq!(result.left.id, left);
        assert_eq!(result.right.id, right);
        assert_eq!(
            result.left.indexed_version,
            resources::digest(original.as_bytes())
        );
        assert_eq!(
            result.right.current_version,
            resources::digest(other.as_bytes())
        );
        assert_eq!(result.changes.len(), 1);
        assert!(
            result.changes[0].removed == "BODY_SENTINEL\n"
                && result.changes[0].added == "OTHER_CONTENT\n"
        );
        assert!(compare(&db, &left, &copy).unwrap().changes.is_empty());
        assert!(matches!(
            compare(&db, &left, &id(&alias.join("SKILL.md"))),
            Err(CompareError::SameResource)
        ));
        assert!(matches!(
            compare(&db, "sample", &right),
            Err(CompareError::Source {
                side: CompareSide::Left,
                kind: IndexError::NotFound
            })
        ));
        let mcp: String = db
            .query_row(
                "SELECT resource FROM local_entries WHERE data->>'kind'='Mcp'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(matches!(
            compare(&db, &left, &mcp),
            Err(CompareError::UnsupportedKind(CompareSide::Right))
        ));
        assert_eq!(count, db.total_changes());
        assert_eq!(before, a.metadata().unwrap().modified().unwrap());
        assert!(fs::read(&a).unwrap() == original.as_bytes());
        fs::write(&c, original).unwrap();
        assert!(
            matches!(compare(&db,&left,&right),Err(CompareError::Changed{side:CompareSide::Right,indexed_version,current_version}) if indexed_version!=current_version)
        );
        resources::refresh(&mut db, &clients).unwrap();
        assert!(compare(&db, &left, &right).unwrap().changes.is_empty());
        fs::rename(&c, root.join("moved")).unwrap();
        assert!(matches!(
            compare(&db, &left, &right),
            Err(CompareError::Source {
                side: CompareSide::Right,
                kind: IndexError::NotFound
            })
        ));
        fs::hard_link(&a, &c).unwrap();
        assert!(matches!(
            compare(&db, &left, &right),
            Err(CompareError::Replaced(CompareSide::Right))
        ));
        drop(db);
        assert!(
            !fs::read(db_file)
                .unwrap()
                .windows(13)
                .any(|w| w == b"BODY_SENTINEL")
        );
    }

    #[test]
    fn compare_resources_handles_project_copies_and_invalid_utf8() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let user = home.join(".codex/skills/demo/SKILL.md");
        let repo = home.join("repo");
        let project = repo.join(".agents/skills/demo/SKILL.md");
        for file in [&user, &project] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
        }
        let content = "---\nname: demo\ndescription: demo\n---\n";
        fs::write(&user, content).unwrap();
        fs::write(&project, format!("{content}project")).unwrap();
        let mut db = crate::storage::open(&home.join("index.db")).unwrap();
        resources::inventory::register_project(&db, &repo).unwrap();
        let agents = resources::initialize(&mut db, home.into(), None).unwrap();
        let left = agents::read_skill_file(&user).unwrap().id;
        let right = agents::read_skill_file(&project).unwrap().id;
        let diff = compare(&db, &left, &right).unwrap();
        assert_eq!(diff.changes.len(), 1);
        assert!(diff.changes[0].added == "project" && diff.changes[0].removed.is_empty());
        fs::write(&project, [0xff]).unwrap();
        resources::refresh(&mut db, &agents).unwrap();
        assert!(matches!(
            compare(&db, &left, &right),
            Err(CompareError::InvalidText(CompareSide::Right))
        ));
    }
}
