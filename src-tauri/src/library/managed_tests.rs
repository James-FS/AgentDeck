#![cfg(windows)]
use super::*;
use std::process::Command;
struct Fixture {
    tmp: tempfile::TempDir,
    db: Connection,
    agents: Vec<resources::Agent>,
}
fn fixture() -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    for client in [".codex", ".claude"] {
        fs::create_dir_all(tmp.path().join(client).join("skills")).unwrap()
    }
    let mut db = crate::storage::open(&tmp.path().join("skills.db")).unwrap();
    let agents = resources::initialize(&mut db, tmp.path().into(), None).unwrap();
    assert_eq!(agents.len(), 2);
    Fixture { tmp, db, agents }
}
fn path(a: &resources::Agent) -> PathBuf {
    Path::new(&a.root).join("skills/probe")
}
fn send(
    db: &mut Connection,
    i: &LibraryItem,
    a: &resources::Agent,
    mode: ConflictMode,
) -> Result<LinkResult> {
    mutate(db, |c| distribute(c, &i.id, &a.id, Scope::User, mode))
}
fn linked(r: LinkResult) -> String {
    match r {
        LinkResult::Linked(s) => s,
        _ => panic!("expected new link"),
    }
}
#[test]
fn import_and_boundaries() {
    let f = fixture();
    let p = f.tmp.path().join("probe");
    fs::create_dir(&p).unwrap();
    fs::write(p.join("SKILL.md"), "sample").unwrap();
    fs::write(p.join("probe.cmd"), "echo bad > executed").unwrap();
    assert!(inspect_import(&p).unwrap().client_root.is_none());
    let i = import(&f.db, &p).unwrap();
    let src = source(&f.db, &i).unwrap();
    assert_eq!(
        tree(&p, None, false).unwrap(),
        tree(&src, None, false).unwrap()
    );
    assert!(!src.join("executed").exists() && !p.join("executed").exists());
    assert!(matches!(create(&f.db, "probe"), Err(AlreadyExists)));
    for name in ["..", "..\\evil", "x:stream", "C:\\probe", "CON", ".hidden"] {
        assert!(matches!(create(&f.db, name), Err(UnsafePath)))
    }
    let plugin = f.tmp.path().join("plug");
    fs::create_dir(&plugin).unwrap();
    fs::write(plugin.join("plugin.json"), r#"{"name":"plug"}"#).unwrap();
    assert_eq!(import(&f.db, &plugin).unwrap().kind, "Plugin");
    junction::create(&p, plugin.join("escape")).unwrap();
    assert!(matches!(import(&f.db, &plugin), Err(UnsafePath)));
    junction::delete(plugin.join("escape")).unwrap();
}
#[test]
fn multiple_links_and_health() {
    let mut f = fixture();
    let i = create(&f.db, "probe").unwrap();
    let src = source(&f.db, &i).unwrap();
    let a = &f.agents[0];
    let b = &f.agents[1];
    let id = linked(send(&mut f.db, &i, a, ConflictMode::Reject).unwrap());
    assert_eq!(
        send(&mut f.db, &i, a, ConflictMode::Reject).unwrap(),
        LinkResult::AlreadyLinked(id.clone())
    );
    let second = linked(send(&mut f.db, &i, b, ConflictMode::Reject).unwrap());
    assert_eq!(
        f.db.query_row(
            "SELECT count(*) FROM bindings WHERE data->>'management'='Managed'",
            [],
            |r| r.get::<_, u32>(0)
        )
        .unwrap(),
        2
    );
    assert!(matches!(delete(&f.db,&i.id),Err(StillDistributed(ids)) if ids.len()==2));
    assert_eq!(
        fs::read(path(a).join("SKILL.md")).unwrap(),
        fs::read(src.join("SKILL.md")).unwrap()
    );
    mutate(&mut f.db, |c| remove(c, &id)).unwrap();
    assert!(!exists(&path(a)).unwrap() && points(&path(b), &src).unwrap());
    fs::remove_dir(path(b)).unwrap();
    let before = f.db.total_changes();
    assert_eq!(
        health(&f.db).unwrap(),
        vec![HealthIssue::BrokenLink(second.clone())]
    );
    assert_eq!(before, f.db.total_changes());
    mutate(&mut f.db, |c| repair(c, &second, RepairAction::Recreate)).unwrap();
    let moved = f.tmp.path().join("moved");
    fs::rename(&src, &moved).unwrap();
    let issues = health(&f.db).unwrap();
    assert!(
        issues.contains(&HealthIssue::SourceMissing(i.id.clone()))
            && issues.contains(&HealthIssue::BrokenLink(second.clone()))
    );
    fs::rename(&moved, &src).unwrap();
    mutate(&mut f.db, |c| remove(c, &second)).unwrap();
    assert_eq!(src.read_dir().unwrap().count(), 1);
    assert!(src.join("SKILL.md").is_file());
}
#[test]
fn drift_is_never_removed() {
    let mut f = fixture();
    let a = &f.agents[0];
    let p = path(a);
    let i = create(&f.db, "probe").unwrap();
    let src = source(&f.db, &i).unwrap();
    let id = linked(send(&mut f.db, &i, a, ConflictMode::Reject).unwrap());
    fs::remove_dir(&p).unwrap();
    fs::create_dir(&p).unwrap();
    fs::write(p.join("user"), "keep").unwrap();
    for _ in 0..2 {
        assert_eq!(remove(&f.db, &id), Err(TargetDrift));
        assert_eq!(repair(&f.db, &id, RepairAction::Recreate), Err(TargetDrift));
        assert!(
            health(&f.db)
                .unwrap()
                .contains(&HealthIssue::TargetDrift(id.clone()))
        );
        assert_eq!(fs::read(p.join("user")).unwrap(), b"keep");
        if check(&p).is_ok() {
            let other = f.tmp.path().join("other");
            fs::rename(&p, &other).unwrap();
            junction::create(&other, &p).unwrap();
        }
    }
    fs::remove_dir(&p).unwrap();
    assert!(src.join("SKILL.md").exists());
}
#[test]
fn conflicts() {
    let mut f = fixture();
    let a = &f.agents[0];
    let p = path(a);
    let i = create(&f.db, "probe").unwrap();
    let src = source(&f.db, &i).unwrap();
    fs::write(&p, "unrelated").unwrap();
    assert_eq!(
        send(&mut f.db, &i, a, ConflictMode::BackupAndReplace),
        Err(Conflict(LinkConflict::UnrelatedOrOtherManaged))
    );
    fs::remove_file(&p).unwrap();
    copy(&src, &p, false).unwrap();
    assert_eq!(
        send(&mut f.db, &i, a, ConflictMode::Reject),
        Err(Conflict(LinkConflict::IdenticalCopy))
    );
    fs::write(p.join("SKILL.md"), "different").unwrap();
    assert_eq!(
        send(&mut f.db, &i, a, ConflictMode::Reject),
        Err(Conflict(LinkConflict::DifferentCopy))
    );
    let id = linked(send(&mut f.db, &i, a, ConflictMode::BackupAndReplace).unwrap());
    let backup_id: String =
        f.db.query_row(
            "SELECT id FROM operations WHERE action='replace-copy'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(
        fs::read(
            backup::location(&f.db)
                .unwrap()
                .join(backup_id)
                .join("snapshot/SKILL.md")
        )
        .unwrap(),
        b"different"
    );
    remove(&f.db, &id).unwrap();
}
#[test]
fn conversion_and_recycle_boundaries() {
    let mut f = fixture();
    let p = path(&f.agents[0]);
    fs::create_dir(&p).unwrap();
    fs::write(p.join("SKILL.md"), "native").unwrap();
    resources::refresh(&mut f.db, &f.agents).unwrap();
    let id: String =
        f.db.query_row("SELECT id FROM bindings", [], |r| r.get(0))
            .unwrap();
    assert_eq!(
        trash_with(&f.db, &id, |_| Err(RecycleBinUnavailable)),
        Err(RecycleBinUnavailable)
    );
    let failed = mutate(&mut f.db, |c| {
        convert_with(c, &id, true, |_, _| Err(LinkFailed))
    });
    assert!(matches!(failed, Err(ConversionPreserved { .. })));
    assert_eq!(fs::read(p.join("SKILL.md")).unwrap(), b"native");
    assert!(check(&p).is_ok());
    let d = linked(mutate(&mut f.db, |c| convert(c, &id, true)).unwrap());
    assert!(junction::exists(&p).unwrap());
    assert_eq!(fs::read(p.join("SKILL.md")).unwrap(), b"native");
    assert!(native(&f.db, &id).is_err());
    remove(&f.db, &d).unwrap();
}
#[test]
fn denied_junction() {
    let mut f = fixture();
    let a = &f.agents[0];
    let p = path(a);
    let i = create(&f.db, "probe").unwrap();
    assert!(
        Command::new("icacls")
            .arg(p.parent().unwrap())
            .args(["/deny", "*S-1-1-0:(AD)"])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        send(&mut f.db, &i, a, ConflictMode::Reject),
        Err(PermissionDenied)
    );
    assert!(!exists(&p).unwrap());
    assert_eq!(p.parent().unwrap().read_dir().unwrap().count(), 0);
    assert_eq!(
        tree(&source(&f.db, &i).unwrap(), None, false).unwrap(),
        i.version
    );
}

#[test]
fn custom_root_identical_copy_and_invalid_reference() {
    let mut f = fixture();
    let custom = f.tmp.path().join("custom");
    fs::create_dir(&custom).unwrap();
    register(&f.db, &custom).unwrap();
    let i = create(&f.db, "probe").unwrap();
    let src = source(&f.db, &i).unwrap();
    assert!(src.starts_with(custom.canonicalize().unwrap()));
    let a = &f.agents[0];
    let entry = path(a);
    copy(&src, &entry, false).unwrap();
    let id = linked(send(&mut f.db, &i, a, ConflictMode::BackupAndReplace).unwrap());
    assert!(points(&entry, &src).unwrap());
    f.db.execute("UPDATE distributions SET instance_id='unknown'", [])
        .unwrap();
    assert!(
        health(&f.db)
            .unwrap()
            .contains(&HealthIssue::InvalidReference(id.clone()))
    );
    assert!(remove(&f.db, &id).is_err());
    assert!(points(&entry, &src).unwrap());
    unlink(&entry, &src).unwrap();
    repair(&f.db, &id, RepairAction::ForgetMissing).unwrap();
    assert!(list(&f.db).unwrap().distributions.is_empty());
}
#[test]
fn read_only_and_unregistered_are_never_trashed() {
    let mut f = fixture();
    let dir = path(&f.agents[0]);
    fs::create_dir(&dir).unwrap();
    fs::write(dir.join("SKILL.md"), "content").unwrap();
    resources::refresh(&mut f.db, &f.agents).unwrap();
    let id: String =
        f.db.query_row("SELECT id FROM bindings", [], |r| r.get(0))
            .unwrap();
    for source in ["Builtin", "CacheOnly", "Plugin"] {
        f.db.execute(
            "UPDATE bindings SET data=json_set(data,'$.source',?)",
            [source],
        )
        .unwrap();
        assert_eq!(
            trash_with(&f.db, &id, |_| panic!("unexpected shell invocation")),
            Err(Unsupported)
        );
    }
    assert_eq!(
        trash_with(&f.db, "unknown", |_| panic!("unexpected shell invocation")),
        Err(Unsupported)
    );
    assert_eq!(fs::read(dir.join("SKILL.md")).unwrap(), b"content");
}

#[test]
fn discovered_copy_preserves_native() {
    let mut f = fixture();
    let p = path(&f.agents[0]);
    fs::create_dir(&p).unwrap();
    fs::write(p.join("SKILL.md"), "native").unwrap();
    resources::refresh(&mut f.db, &f.agents).unwrap();
    let id: String =
        f.db.query_row("SELECT id FROM skills", [], |r| r.get(0))
            .unwrap();
    let i = mutate(&mut f.db, |c| import_native(c, &id)).unwrap();
    assert_eq!(tree(&p, None, false).unwrap(), i.version);
    assert_ne!(p.canonicalize().unwrap(), source(&f.db, &i).unwrap());
    assert!(native(&f.db, &id).is_ok());
    assert!(list(&f.db).unwrap().distributions.is_empty());
}

#[test]
fn unlink_rejects_same_id_retarget_after_precheck() {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("source");
    let other = tmp.path().join("other");
    let entry = tmp.path().join("entry");
    let template = tmp.path().join("template");
    fs::create_dir(&src).unwrap();
    fs::create_dir(&other).unwrap();
    fs::write(src.join("sentinel"), "source-kept-r1").unwrap();
    fs::write(other.join("sentinel"), "other-kept-r1").unwrap();
    junction::create(&src, &entry).unwrap();
    junction::create(&other, &template).unwrap();
    let src = src.canonicalize().unwrap();
    let other = other.canonicalize().unwrap();
    let original = identity(&entry).unwrap();
    assert!(points(&entry, &src).unwrap());
    // Use the second disposable junction's valid buffer to retarget the
    // original object in place, between the two phases of unlink.
    let open = |p: &Path| {
        fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
            .open(p)
            .unwrap()
    };
    let data = reparse_data(&open(&template)).unwrap();
    let handle = open(&entry);
    // FSCTL_SET_REPARSE_POINT, synchronous. No deletion/recreation of entry.
    let ok = unsafe {
        DeviceIoControl(
            handle.as_raw_handle(),
            0x900a4,
            data.as_ptr().cast(),
            data.len() as u32,
            std::ptr::null_mut(),
            0,
            &mut 0,
            std::ptr::null_mut(),
        )
    };
    assert_ne!(ok, 0, "{}", io::Error::last_os_error());
    drop(handle);
    assert_eq!(identity(&entry).unwrap(), original);
    assert_eq!(unlink_checked(&entry, &src, &original), Err(TargetDrift));
    assert!(points(&entry, &other).unwrap());
    assert!(fs::read(src.join("sentinel")).unwrap() == b"source-kept-r1");
    assert!(fs::read(other.join("sentinel")).unwrap() == b"other-kept-r1");
    unlink(&entry, &other).unwrap();
    unlink(&template, &other).unwrap();
}

#[test]
fn manual_registration_with_distribution_must_be_unlinked_first() {
    use resources::{Discovery, IndexError, RegistrationChange};
    let mut f = fixture();
    let root = f.tmp.path().join("custom");
    let skill = root.join("skills/local");
    fs::create_dir_all(&skill).unwrap();
    fs::write(skill.join("SKILL.md"), "local").unwrap();
    assert_eq!(
        inspect_import(&skill).unwrap().client_root.as_deref(),
        Some(root.as_path())
    );
    let manual = crate::agents::codex::discover(root, Discovery::Manual)
        .unwrap()
        .unwrap();
    f.agents.push(manual.clone());
    resources::refresh(&mut f.db, &f.agents).unwrap();
    let item = create(&f.db, "probe").unwrap();
    let link = linked(send(&mut f.db, &item, &manual, ConflictMode::Reject).unwrap());
    let remove_client = |db: &mut Connection| {
        resources::unregister(db, RegistrationChange::RemoveAgent(manual.id.clone()))
    };
    assert!(matches!(
        remove_client(&mut f.db),
        Err(resources::Failure {
            kind: IndexError::StillLinked,
            ..
        })
    ));
    assert!(path(&manual).join("SKILL.md").is_file());
    mutate(&mut f.db, |tx| remove(tx, &link)).unwrap();
    remove_client(&mut f.db).unwrap();
    assert_eq!(fs::read_to_string(skill.join("SKILL.md")).unwrap(), "local");
    assert!(source(&f.db, &item).unwrap().join("SKILL.md").is_file());
    assert!(
        resources::unregister(
            &mut f.db,
            RegistrationChange::RemoveAgent(f.agents[0].id.clone())
        )
        .is_err()
    );
}

#[test]
fn project_links_roundtrip_across_clients() {
    let mut f = fixture();
    let home = f.tmp.path();
    fs::create_dir_all(home.join(".dsh/skills")).unwrap();
    let agents = resources::rescan(
        &mut f.db,
        home.into(),
        None,
        None,
        resources::ScanMode::Refresh,
    )
    .unwrap();
    assert_eq!(agents.len(), 3);
    let project = home.join("project");
    fs::create_dir(&project).unwrap();
    let p = resources::register_project(&mut f.db, &project).unwrap();
    let item = create(&f.db, "project-demo").unwrap();
    let src = source(&f.db, &item).unwrap();
    let scope = Scope::Project(p.id.clone());
    let mut ids = vec![];
    for a in &agents {
        let link = mutate(&mut f.db, |db| {
            distribute(db, &item.id, &a.id, scope.clone(), ConflictMode::Reject)
        })
        .unwrap();
        ids.push(linked(link));
    }
    for key in [".agents", ".claude", ".dsh"] {
        let path = project.join(key).join("skills/project-demo");
        assert_eq!(path.canonicalize().unwrap(), src);
    }
    let count:i32=f.db.query_row("SELECT count(*) FROM local_entries WHERE data->>'kind'='Skill' AND data->>'storage'='Managed' AND json_extract(data,'$.scope.Project.id')=?",[&p.id],|r|r.get(0)).unwrap();
    assert_eq!(count, 4);
    let remove = || {
        resources::RegistrationChange::RemoveProject(
            project.canonicalize().unwrap().to_str().unwrap().into(),
        )
    };
    assert!(matches!(
        resources::unregister(&mut f.db, remove()),
        Err(resources::Failure {
            kind: resources::IndexError::StillLinked,
            ..
        })
    ));
    assert!(matches!(
        distribute(
            &f.db,
            &item.id,
            &agents[0].id,
            Scope::Project("project:unknown".into()),
            ConflictMode::Reject
        ),
        Err(NotFound)
    ));
    for id in ids {
        mutate(&mut f.db, |db| super::remove(db, &id)).unwrap();
        assert!(src.join("SKILL.md").is_file());
    }
    resources::unregister(&mut f.db, remove()).unwrap();
}
#[test]
fn project_reparse_parent_cannot_redirect_distribution() {
    let mut f = fixture();
    let project = f.tmp.path().join("project");
    let other = f.tmp.path().join("other");
    fs::create_dir(&project).unwrap();
    fs::create_dir(&other).unwrap();
    let p = resources::register_project(&mut f.db, &project).unwrap();
    let item = create(&f.db, "demo").unwrap();
    let a = f
        .agents
        .iter()
        .find(|a| a.client == resources::Client::Codex)
        .unwrap();
    junction::create(&other, project.join(".agents")).unwrap();
    assert!(matches!(
        distribute(
            &f.db,
            &item.id,
            &a.id,
            Scope::Project(p.id),
            ConflictMode::Reject
        ),
        Err(UnsafePath)
    ));
    assert!(!other.join("skills").exists());
}
#[test]
fn folder_registration_checks_identity_and_preserves_files() {
    let f = fixture();
    let folder = f.tmp.path().join("standalone");
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("plugin.json"), r#"{"name":"test"}"#).unwrap();
    register_folder(&f.db, &folder).unwrap();
    assert!(matches!(
        register_folder(&f.db, &folder),
        Err(AlreadyExists)
    ));
    let entry = list(&f.db).unwrap().folders.pop().unwrap();
    assert_eq!(entry.kind, "Plugin");
    let copied = copy_folder(&f.db, &entry.id).unwrap();
    let target = source(&f.db, &copied).unwrap();
    fs::write(target.join("extra.txt"), "changed").unwrap();
    assert!(matches!(undo_import(&f.db, &copied.id), Err(TargetDrift)));
    fs::rename(&folder, folder.with_file_name("old")).unwrap();
    fs::create_dir(&folder).unwrap();
    fs::write(folder.join("plugin.json"), r#"{"name":"replacement"}"#).unwrap();
    assert!(matches!(copy_folder(&f.db, &entry.id), Err(TargetDrift)));
    forget_folder(&f.db, &entry.id).unwrap();
    assert!(list(&f.db).unwrap().folders.is_empty());
    assert!(folder.join("plugin.json").is_file());
    assert!(target.join("extra.txt").is_file());
}
