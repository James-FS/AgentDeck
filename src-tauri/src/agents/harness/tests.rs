use super::*;

const VALID: &str = "\u{feff}---\r\nname: sample-skill\r\ndescription: >-\r\n  first\r\n  line\r\ndisable-model-invocation: true\r\nuser-invocable: false\r\n---\r\n# Synthetic";
const INVALID: &[u8] = b"---\nname: Invalid_Name\ndescription: content\n---";
const OTHER: &str = "---\nname: flat-skill\ndescription: flat text\nuser-invocable: 'OFF'\ndisable-model-invocation: 1\n---\nBody";

fn snapshot(file: &Path) -> (String, u64, std::time::SystemTime) {
    let metadata = file.metadata().unwrap();
    (
        digest(&fs::read(file).unwrap()),
        metadata.len(),
        metadata.modified().unwrap(),
    )
}

#[test]
fn discovers_and_scans_instance_local_skills_read_only() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join(".dsh");
    assert!(
        discover(root.clone(), Discovery::DefaultHome)
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        discover(root.clone(), Discovery::Manual),
        Err(IndexError::InvalidRoot)
    ));
    assert!(matches!(
        discover("relative".into(), Discovery::Environment),
        Err(IndexError::InvalidRoot)
    ));

    let skills = root.join("skills");
    for dir in ["bundle", "broken", "missing", ".system/ignored"] {
        fs::create_dir_all(skills.join(dir)).unwrap();
    }
    let valid = skills.join("bundle/SKILL.md");
    let invalid = skills.join("broken/SKILL.md");
    let other = skills.join("flat.md");
    let ignored = skills.join(".system/ignored/SKILL.md");
    let config = root.join("cordis.patch.yml");
    fs::write(&valid, VALID).unwrap();
    fs::write(&invalid, INVALID).unwrap();
    fs::write(&other, OTHER).unwrap();
    fs::write(&ignored, VALID).unwrap();
    fs::write(&config, "deliberately unparsed").unwrap();
    let files = [&valid, &invalid, &other, &ignored, &config];
    let before = files.map(|file| snapshot(file));

    let agent = discover(root.clone(), Discovery::DefaultHome)
        .unwrap()
        .unwrap();
    assert_eq!(agent.client, CLIENT);
    assert_eq!(agent.discovery, Discovery::DefaultHome);
    assert_eq!(agent.capabilities, vec![Capability::ReadUserSkills]);
    assert_eq!(
        agent.root,
        path_text(&root.canonicalize().unwrap()).unwrap()
    );
    let entries = scan(&agent, &SkillCache::new()).unwrap();
    assert_eq!(entries.len(), 4);
    for (_, binding) in &entries {
        assert_eq!(binding.instance_id, agent.id);
        assert_eq!(binding.source, Source::User);
        assert_eq!(binding.scope, Scope::User);
        assert_eq!(binding.state, ConfigState::Unknown);
        assert_eq!(binding.operations, vec![Operation::Inspect]);
    }
    let (summary, binding) = entries
        .iter()
        .find(|(s, _)| s.name == "sample-skill")
        .unwrap();
    assert_eq!(summary.description, "first line");
    assert_eq!(summary.status, FileStatus::Normal);
    assert_eq!(summary.version.as_deref(), Some(before[0].0.as_str()));
    assert_eq!(
        binding.target,
        path_text(&valid.canonicalize().unwrap()).unwrap()
    );
    assert!(
        entries
            .iter()
            .any(|(s, _)| s.status == FileStatus::Invalid && s.name == "broken")
    );
    assert!(
        entries
            .iter()
            .any(|(s, _)| s.status == FileStatus::Missing && s.version.is_none())
    );
    assert!(
        entries
            .iter()
            .any(|(s, _)| s.name == "flat-skill" && s.description == "flat text")
    );
    assert_eq!(files.map(|file| snapshot(file)), before);
}

#[test]
fn preserves_instance_bindings_and_refreshes_from_bytes() {
    let tmp = tempfile::tempdir().unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    let file = first.join("skills/shared/SKILL.md");
    let linked = second.join("skills/linked/SKILL.md");
    let copy = second.join("skills/copy/SKILL.md");
    for entry in [&file, &linked, &copy] {
        fs::create_dir_all(entry.parent().unwrap()).unwrap();
    }
    fs::write(&file, VALID).unwrap();
    fs::hard_link(&file, &linked).unwrap();
    fs::copy(&file, &copy).unwrap();
    let first = discover(first, Discovery::Environment).unwrap().unwrap();
    let second = discover(second, Discovery::Manual).unwrap().unwrap();
    assert_ne!(first.id, second.id);
    let mut old = scan(&first, &SkillCache::new()).unwrap();
    let (mut summary, old_binding) = old.pop().unwrap();
    let id = summary.id.clone();
    let version = summary.version.clone();
    summary.description = "foreign cached description".into();
    let cache = SkillCache::from([(id.clone(), summary)]);
    let entries = scan(&second, &cache).unwrap();
    let (shared, binding) = entries.iter().find(|(s, _)| s.id == id).unwrap();
    assert_eq!(shared.description, "first line");
    assert_eq!(shared.version, version);
    assert_ne!(binding.id, old_binding.id);
    assert_eq!(binding.instance_id, second.id);
    assert_eq!(binding.source, Source::Custom);
    assert!(
        binding
            .target
            .ends_with(&format!("linked{}SKILL.md", std::path::MAIN_SEPARATOR))
    );
    assert!(
        entries
            .iter()
            .any(|(s, _)| s.id != id && s.version == version)
    );

    let before = snapshot(&file);
    fs::write(&file, VALID.replace("first", "other")).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(before.2)
        .unwrap();
    let edited = snapshot(&file);
    assert_ne!(edited.0, before.0);
    assert_eq!((edited.1, edited.2), (before.1, before.2));

    let (refreshed, binding) = scan(&first, &cache).unwrap().pop().unwrap();
    assert_eq!(refreshed.id, id);
    assert_eq!(binding.id, old_binding.id);
    assert_eq!(refreshed.description, "other line");
    assert_eq!(refreshed.version.as_deref(), Some(edited.0.as_str()));
    assert_eq!(snapshot(&file), edited);
}

#[test]
fn rejects_invalid_harness_headers() {
    for input in [
        b"only a body".as_slice(),
        b"---\nname: sample\n---",
        b"---\nname: bad--name\ndescription: valid\n---",
        b"---\nname: sample\ndescription: valid\nuser-invocable: maybe\n---",
        b"---\nname: sample\ndescription: valid\nuser-invocable: null\n---",
    ] {
        assert!(parse(input).is_none());
    }
}

#[test]
fn one_physical_file_can_have_different_client_parse_results() {
    use crate::agents::claude;

    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().to_path_buf();
    let folder = root.join("skills/body-only");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("SKILL.md"), "A Claude-only Skill body").unwrap();
    let claude = claude::discover(root.clone(), Discovery::Manual)
        .unwrap()
        .unwrap();
    let harness = discover(root, Discovery::Manual).unwrap().unwrap();
    let (claude_summary, claude_binding) = claude::scan(&claude, &SkillCache::new())
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(claude_summary.status, FileStatus::Normal);
    let id = claude_summary.id.clone();
    let version = claude_summary.version.clone();

    let (harness_summary, harness_binding) =
        scan(&harness, &SkillCache::from([(id.clone(), claude_summary)]))
            .unwrap()
            .pop()
            .unwrap();
    assert_eq!(harness_summary.status, FileStatus::Invalid);
    assert_eq!(harness_summary.id, id);
    assert_eq!(harness_summary.version, version);
    assert_eq!(harness_binding.target, claude_binding.target);
    assert_ne!(harness_binding.instance_id, claude_binding.instance_id);
    assert_ne!(harness_binding.id, claude_binding.id);
}
