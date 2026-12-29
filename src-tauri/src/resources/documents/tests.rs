use super::*;
use crate::resources::{RegistrationChange, inventory::register_project, unregister};
use std::fs;

#[cfg(windows)]
#[test]
fn windows_spelling_keeps_one_internal_binding() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("ProjectCase");
    fs::create_dir(&root).unwrap();
    let path = root.join("Notes.md");
    fs::write(&path, "synthetic").unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, &root).unwrap();
    let a = select(&db, &project.id, &[path]).unwrap();
    let b = select(
        &db,
        &project.id,
        &[temp.path().join("projectcase").join("notes.md")],
    )
    .unwrap();
    assert!(!b[0].external);
    assert_eq!(
        bind(&mut db, &project.id, &a, &[properties("first")]).unwrap(),
        bind(&mut db, &project.id, &b, &[properties("second")]).unwrap()
    );
    assert_eq!(count(&db, &project.id).unwrap(), 1);
}

fn properties(alias: &str) -> DocumentProperties {
    DocumentProperties {
        alias: alias.into(),
        category: DocumentCategory::Design,
        pinned: true,
        position: 0,
    }
}

#[test]
fn shared_external_binding_survives_restart_and_project_removal() {
    let temp = tempfile::tempdir().unwrap();
    let db_path = temp.path().join("index.db");
    let shared = temp.path().join("shared.md");
    fs::write(&shared, "# shared").unwrap();
    let mut db = crate::storage::open(&db_path).unwrap();
    let projects: Vec<_> = ["alpha", "beta"]
        .map(|name| {
            let root = temp.path().join(name);
            fs::create_dir(&root).unwrap();
            register_project(&db, &root).unwrap()
        })
        .into();
    let mut ids = Vec::new();
    for project in &projects {
        let selected = select(&db, &project.id, std::slice::from_ref(&shared)).unwrap();
        assert!(selected[0].external);
        let id = bind(
            &mut db,
            &project.id,
            &selected,
            &[properties(&project.name)],
        )
        .unwrap()
        .remove(0);
        assert_eq!(
            bind(&mut db, &project.id, &selected, &[properties("duplicate")]).unwrap(),
            std::slice::from_ref(&id)
        );
        ids.push(id);
    }
    drop(db);
    let mut db = crate::storage::open(&db_path).unwrap();
    assert_eq!(
        list(&db, &projects[1].id).unwrap()[0].properties.alias,
        "beta"
    );
    unregister(
        &mut db,
        RegistrationChange::RemoveProject(projects[0].root().into()),
    )
    .unwrap();
    assert!(list(&db, &projects[0].id).is_err());
    assert_eq!(
        read(&db, &projects[1].id, &ids[1]).unwrap().text,
        "# shared"
    );
    unbind(&db, &projects[1].id, &ids[1]).unwrap();
    assert_eq!(fs::read_to_string(&shared).unwrap(), "# shared");
}

#[test]
fn stale_entry_requires_explicit_relocation() {
    let temp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, temp.path()).unwrap();
    let file = temp.path().join("design.md");
    let previous = temp.path().join("previous.md");
    fs::write(&file, "original").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&file)).unwrap();
    assert_eq!(picked[0].path, "design.md");
    let id = bind(&mut db, &project.id, &picked, &[properties("design")])
        .unwrap()
        .remove(0);
    fs::rename(&file, previous).unwrap();
    assert_eq!(
        list(&db, &project.id).unwrap()[0].status,
        DocumentStatus::Missing
    );
    fs::write(&file, "replacement").unwrap();
    assert_eq!(
        list(&db, &project.id).unwrap()[0].status,
        DocumentStatus::Changed
    );
    assert!(read(&db, &project.id, &id).is_err());
    assert!(bind(&mut db, &project.id, &picked, &[properties("stale")]).is_err());
    let picked = select(&db, &project.id, &[file]).unwrap();
    relocate(&mut db, &project.id, &id, &picked[0]).unwrap();
    assert_eq!(read(&db, &project.id, &id).unwrap().text, "replacement");
    db.execute(
        "UPDATE project_documents SET path='../escape.md' WHERE id=?",
        [&id],
    )
    .unwrap();
    assert_eq!(
        list(&db, &project.id).unwrap()[0].status,
        DocumentStatus::OutsideScope
    );
    assert!(read(&db, &project.id, &id).is_err());
}

#[test]
fn redirected_link_cannot_read_another_file() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("project");
    let external = temp.path().join("external");
    let internal = root.join("internal");
    for dir in [&internal, &external] {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("readme.md"), "# data").unwrap();
    }
    let link = root.join("link");
    #[cfg(windows)]
    use junction::create as link_dir;
    #[cfg(unix)]
    use std::os::unix::fs::symlink as link_dir;
    link_dir(&internal, &link).unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, &root).unwrap();
    let entry = link.join("readme.md");
    let picked = select(&db, &project.id, std::slice::from_ref(&entry)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("linked")])
        .unwrap()
        .remove(0);
    #[cfg(windows)]
    {
        junction::delete(&link).unwrap();
        fs::remove_dir(&link).unwrap();
    }
    #[cfg(unix)]
    fs::remove_file(&link).unwrap();
    link_dir(&external, &link).unwrap();
    assert!(select(&db, &project.id, &[entry]).is_err());
    assert_eq!(
        list(&db, &project.id).unwrap()[0].status,
        DocumentStatus::OutsideScope
    );
    assert!(read(&db, &project.id, &id).is_err());
}

#[cfg(windows)]
#[test]
fn denied_file_remains_bound() {
    use std::process::Command;
    let temp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, temp.path()).unwrap();
    let path = temp.path().join("design.md");
    fs::write(&path, "# synthetic").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("ACL")])
        .unwrap()
        .remove(0);
    let denied = Command::new("icacls")
        .arg(&path)
        .args(["/deny", "*S-1-1-0:(R)"])
        .output()
        .unwrap();
    assert!(denied.status.success());
    let observed = list(&db, &project.id);
    let content = read(&db, &project.id, &id);
    let removed = Command::new("icacls")
        .arg(&path)
        .args(["/remove:d", "*S-1-1-0"])
        .output()
        .unwrap();
    assert!(removed.status.success());
    assert_eq!(
        observed.unwrap()[0].status,
        DocumentStatus::PermissionDenied
    );
    assert!(matches!(content, Err(IndexError::PermissionDenied)));
    assert_eq!(read(&db, &project.id, &id).unwrap().text, "# synthetic");
}

#[test]
fn document_edit_checks_preview_preserves_format_and_restores_with_backup() {
    use super::super::write::{self, Change, Error};
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let project = register_project(&db, tmp.path()).unwrap();
    let path = tmp.path().join("AGENTS.md");
    let original = "\u{feff}# synthetic\r\nprevious\r\n";
    fs::write(&path, original).unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("Instructions")])
        .unwrap()
        .remove(0);
    let before = read(&db, &project.id, &id).unwrap();
    let draft = "# synthetic\ncurrent";
    let plan =
        write::preview_document(&db, &project.id, &id, &before.version, draft, None).unwrap();
    let apply = |db: &mut Connection, confirmation: &str| {
        write::apply(
            db,
            &id,
            &before.version,
            Change::Document {
                project_id: &project.id,
                draft,
                confirmation,
                application: None,
            },
        )
    };
    assert!(matches!(
        apply(&mut db, "different-preview"),
        Err(Error::Conflict(_))
    ));
    let backup = apply(&mut db, &plan.token).unwrap();
    let updated = read(&db, &project.id, &id).unwrap();
    assert_eq!(updated.text, "\u{feff}# synthetic\r\ncurrent\r\n");
    fs::write(&path, "external").unwrap();
    assert!(matches!(
        write::apply(
            &mut db,
            &backup,
            &digest(b"external"),
            Change::Restore(false)
        ),
        Err(Error::ExternalConflict(_))
    ));
    assert!(matches!(
        write::apply(
            &mut db,
            &backup,
            &digest(b"external"),
            Change::Restore(true)
        ),
        Err(Error::UnsupportedOperation)
    ));
    fs::write(&path, &updated.text).unwrap();
    let restore = write::preview(&db, &backup).unwrap();
    write::apply(
        &mut db,
        &backup,
        restore.current_version.as_deref().unwrap(),
        Change::Restore(false),
    )
    .unwrap();
    assert_eq!(read(&db, &project.id, &id).unwrap().text, original);
    assert_eq!(write::list(&db, Some(&id), 0).unwrap().len(), 2);
}

#[test]
fn hard_linked_document_stays_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let project = register_project(&db, tmp.path()).unwrap();
    let path = tmp.path().join("AGENTS.md");
    fs::write(&path, "# synthetic").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("Instructions")])
        .unwrap()
        .remove(0);
    fs::hard_link(&path, tmp.path().join("shared.md")).unwrap();
    assert!(!read(&db, &project.id, &id).unwrap().editable);
    assert!(writable(&db, Some(&project.id), &id).is_err());
}

#[test]
fn failed_document_index_commit_keeps_authorized_recovery_copy() {
    use super::super::write::{self, Change, Error};
    let tmp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&tmp.path().join("index.db")).unwrap();
    let project = register_project(&db, tmp.path()).unwrap();
    let path = tmp.path().join("AGENTS.md");
    fs::write(&path, "original").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("Instructions")])
        .unwrap()
        .remove(0);
    let version = read(&db, &project.id, &id).unwrap().version;
    let preview =
        write::preview_document(&db, &project.id, &id, &version, "updated", None).unwrap();
    db.execute_batch("CREATE TRIGGER reject_operation BEFORE INSERT ON operations BEGIN SELECT RAISE(ABORT,'fixture'); END").unwrap();
    let Err(Error::IndexFailed(backup)) = write::apply(
        &mut db,
        &id,
        &version,
        Change::Document {
            project_id: &project.id,
            draft: "updated",
            confirmation: &preview.token,
            application: None,
        },
    ) else {
        panic!("expected the backup ID for the failed index commit");
    };
    assert_eq!(fs::read_to_string(&path).unwrap(), "updated");
    assert_eq!(
        write::read_document_recovery(&db, &project.id, &id, &backup).unwrap(),
        "original"
    );
    assert!(write::read_document_recovery(&db, &project.id, "another", &backup).is_err());
}

#[test]
fn history_preview_expires_when_binding_is_relocated_to_equal_bytes() {
    use super::super::write::{self, Change, Error};
    let temp = tempfile::tempdir().unwrap();
    let mut db = crate::storage::open(&temp.path().join("index.db")).unwrap();
    let project = register_project(&db, temp.path()).unwrap();
    let path = temp.path().join("AGENTS.md");
    fs::write(&path, "original").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    let id = bind(&mut db, &project.id, &picked, &[properties("Rules")])
        .unwrap()
        .remove(0);
    let version = read(&db, &project.id, &id).unwrap().version;
    let planned =
        write::preview_document(&db, &project.id, &id, &version, "updated", None).unwrap();
    let backup = write::apply(
        &mut db,
        &id,
        &version,
        Change::Document {
            project_id: &project.id,
            draft: "updated",
            confirmation: &planned.token,
            application: None,
        },
    )
    .unwrap();
    let preview = write::preview(&db, &backup).unwrap();
    fs::rename(&path, path.with_file_name("previous.md")).unwrap();
    fs::write(&path, "updated").unwrap();
    let picked = select(&db, &project.id, std::slice::from_ref(&path)).unwrap();
    relocate(&mut db, &project.id, &id, &picked[0]).unwrap();
    assert!(matches!(
        write::apply(
            &mut db,
            &backup,
            preview.current_version.as_deref().unwrap(),
            Change::Restore(false)
        ),
        Err(Error::Conflict(_))
    ));
    assert_eq!(fs::read_to_string(path).unwrap(), "updated");
}
