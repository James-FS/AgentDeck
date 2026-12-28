use super::*;
use crate::library::github::{self, GithubCandidate, Prepared};
use serde_json::json;
use std::cell::Cell;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const ROOT: &str = "1111111111111111111111111111111111111111";
const SELECTED: &str = "2222222222222222222222222222222222222222";
const SKILL: &str = "3333333333333333333333333333333333333333";
const EXTRA: &str = "4444444444444444444444444444444444444444";
const DIR: &str = "5555555555555555555555555555555555555555";

fn candidate(repo: &str, subpath: &str, commit: &str) -> GithubCandidate {
    GithubCandidate {
        source: GithubSource {
            repo: repo.into(),
            subpath: subpath.into(),
            commit: commit.into(),
        },
        snapshot: None,
    }
}

fn mock(
    c: &GithubCandidate,
    head: &str,
    text: &str,
    allow_head: bool,
    head_requests: &Cell<usize>,
) -> Result<Prepared> {
    github::prepare_with(c, true, allow_head, |source| {
        download_with(source, |path, media, limit| {
            let tail = path.strip_prefix("/repos/team/repo").unwrap();
            let result = if tail == "/commits?per_page=1" {
                head_requests.set(head_requests.get() + 1);
                assert!(allow_head);
                json!([{ "sha": head }])
            } else if let Some(commit) = tail.strip_prefix("/git/commits/") {
                assert!(matches!(commit, A | B));
                json!({ "sha": commit, "tree": { "sha": ROOT } })
            } else if tail == format!("/git/trees/{ROOT}") {
                json!({ "sha": ROOT, "truncated": false, "tree": [
                    { "path": "sample", "mode": "040000", "type": "tree", "sha": SELECTED },
                    { "path": "outside", "mode": "120000", "type": "blob", "sha": EXTRA, "size": 8 }
                ] })
            } else if tail == format!("/git/trees/{SELECTED}?recursive=1") {
                json!({ "sha": SELECTED, "truncated": false, "tree": [
                    { "path": "scripts/run.cmd", "mode": "100755", "type": "blob", "sha": EXTRA, "size": 8 },
                    { "path": "SKILL.md", "mode": "100644", "type": "blob", "sha": SKILL, "size": text.len() },
                    { "path": "scripts", "mode": "040000", "type": "tree", "sha": DIR }
                ] })
            } else {
                assert_eq!(media, Media::Blob);
                let bytes = match tail.strip_prefix("/git/blobs/").unwrap() {
                    SKILL => text.as_bytes(),
                    EXTRA => b"not run!",
                    _ => panic!("unexpected blob"),
                };
                assert_eq!(limit, bytes.len());
                return Ok(bytes.to_vec());
            };
            assert_eq!((media, limit), (Media::Json, METADATA_LIMIT));
            Ok(serde_json::to_vec(&result).unwrap())
        })
    })
}

#[test]
fn github_mock_pins_default_head_for_import_and_update_and_binds_provenance() {
    let state = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&state.path().join("skills.db")).unwrap();
    let candidate = candidate("https://github.com/team/repo", "sample", "");
    let requests = Cell::new(0);
    let head = mock(&candidate, A, "first version", true, &requests).unwrap();
    let plan = github::preview(&head).unwrap();
    assert_eq!(plan.source.commit, A);
    assert!(!plan.local_snapshot);
    let mut pinned = candidate.clone();
    pinned.source = plan.source;
    assert!(matches!(
        mock(&candidate, B, "first version", false, &requests),
        Err(InvalidPackage)
    ));
    let confirmed = mock(&pinned, B, "first version", false, &requests).unwrap();
    assert_eq!(requests.get(), 1);

    let mut swapped = pinned.clone();
    swapped.source.commit = B.into();
    let wrong = mock(&swapped, B, "first version", false, &requests).unwrap();
    assert_eq!(
        github::import(&mut db, &wrong, &plan.version).unwrap_err(),
        TargetDrift
    );
    assert!(crate::library::list(&db).unwrap().items.is_empty());
    let item = github::import(&mut db, &confirmed, &plan.version).unwrap();
    assert!(item.origin.contains("GithubHttps"));
    let folder = crate::library::source(&db, &item).unwrap();
    assert_eq!(
        fs::read(folder.join("scripts/run.cmd")).unwrap(),
        b"not run!"
    );
    assert!(!folder.join("outside").exists());

    let target = mock(&candidate, B, "second version", true, &requests).unwrap();
    let update = github::update_preview(&db, &item.id, &target).unwrap();
    assert_eq!(update.target.commit, B);
    let mut update_input = candidate.clone();
    update_input.source = update.target.clone();
    let prepared = mock(&update_input, A, "second version", false, &requests).unwrap();
    assert_eq!(requests.get(), 2);
    assert_eq!(
        github::apply(&mut db, &prepared, &update, false),
        Err(ConfirmationRequired)
    );
    fs::write(folder.join("SKILL.md"), "external change").unwrap();
    assert_eq!(
        github::apply(&mut db, &prepared, &update, true),
        Err(TargetDrift)
    );
    assert_eq!(
        fs::read(folder.join("SKILL.md")).unwrap(),
        b"external change"
    );
    let update = github::update_preview(&db, &item.id, &prepared).unwrap();
    let op = github::apply(&mut db, &prepared, &update, true).unwrap();
    assert_eq!(
        fs::read(folder.join("SKILL.md")).unwrap(),
        b"second version"
    );
    let backup = crate::backup::location(&db)
        .unwrap()
        .join(op)
        .join("snapshot/SKILL.md");
    assert_eq!(fs::read(backup).unwrap(), b"external change");
    let recovery = github::update_preview(&db, &item.id, &confirmed).unwrap();
    let failed = github::apply_checked(&mut db, &confirmed, &recovery, true, |path, _| {
        fs::write(
            path.join("SKILL.md"),
            "written by another process after replacement",
        )?;
        Ok(false)
    });
    let Err(RecoveryRequired(op)) = failed else {
        panic!("expected recovery path: {failed:?}")
    };
    assert_eq!(
        fs::read(folder.join("SKILL.md")).unwrap(),
        b"written by another process after replacement"
    );
    let backup = crate::backup::location(&db)
        .unwrap()
        .join(&op)
        .join("snapshot/SKILL.md");
    assert_eq!(fs::read(backup).unwrap(), b"second version");
    let recovery_path = folder
        .parent()
        .unwrap()
        .read_dir()
        .unwrap()
        .map(|e| e.unwrap())
        .find(|e| {
            e.file_name()
                .to_str()
                .unwrap()
                .starts_with(&format!(".github-update-{op}-"))
        })
        .unwrap()
        .path();
    assert_eq!(
        fs::read(recovery_path.join("original/SKILL.md")).unwrap(),
        b"second version"
    );
}

#[test]
fn github_mock_rejects_unsafe_tree_and_failed_http_without_installing() {
    let pinned = candidate(
        &format!("https://github.com/team/repo/tree/{A}/sample"),
        "",
        "",
    );
    let normalized = mock(&pinned, B, "fixture", false, &Cell::new(0)).unwrap();
    assert_eq!(
        github::preview(&normalized).unwrap().source.subpath,
        "sample"
    );

    for (path, mode, kind) in [
        ("../escape", "100644", "blob"),
        ("C:/escape", "100644", "blob"),
        (".GiT", "040000", "tree"),
        ("link", "120000", "blob"),
        ("submodule", "160000", "commit"),
    ] {
        let entry = Entry {
            path: path.into(),
            mode: mode.into(),
            kind: kind.into(),
            sha: SKILL.into(),
            size: Some(1),
        };
        assert!(matches!(plan(vec![entry]), Err(UnsafePath)));
    }
    let result = github::prepare_with(&pinned, true, true, |source| {
        download_with(source, |_, _, _| Err(GithubRequestFailed(403)))
    });
    assert!(matches!(result, Err(GithubRequestFailed(403))));
    let result = github::prepare_with(&pinned, false, true, |_| {
        panic!("isolated transport was invoked")
    });
    assert!(matches!(result, Err(UnsupportedNetworkTransport)));

    let mut get = |_: &str, _: Media, _: usize| {
        Ok(serde_json::to_vec(&json!({ "sha": ROOT, "truncated": true, "tree": [] })).unwrap())
    };
    assert!(matches!(
        tree(&mut get, "/repos/team/repo", ROOT, true),
        Err(GithubContentLimit)
    ));
}
