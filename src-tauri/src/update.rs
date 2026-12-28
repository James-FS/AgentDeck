//! Signed update feeds. Production and isolated tests have separate trust roots.
mod fixture;
#[cfg(windows)]
pub mod release;
use fixture::Target;
pub use fixture::{FixtureLayout, FixturePreview, FixtureReplacement};

use crate::resources::digest;
use ring::signature::{ED25519, UnparsedPublicKey};
use semver::Version;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Debug, Serialize, Type, PartialEq)]
pub enum UpdateError {
    SourceUnavailable,
    SourceIo,
    SourceTooLarge,
    InvalidManifest,
    InvalidSignature,
    MissingSignature,
    IntegrityMismatch,
    NoUpgrade,
    PreviewChanged,
    AlreadyStaged,
    StageFailed,
    FixtureUnavailable,
    FixtureReplaceFailed,
    FixtureRecoveryRequired { backup: String },
}
use UpdateError::*;
const PAYLOAD_LIMIT: u64 = 256 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    version: String,
    sha256: String,
    signature: Option<Vec<u8>>,
}

#[derive(Debug, Serialize, Type)]
pub enum UpdateCheck {
    Offline { current: String },
    Current { current: String },
    Available { current: String, version: String },
}

#[derive(Debug, Serialize, Type)]
pub struct AppUpdatePreview {
    pub version: String,
    pub sha256: String,
    pub bytes: u32,
    pub revision: String,
    pub fixture: Option<FixturePreview>,
    pub installer: bool,
}

#[derive(Debug, Serialize, Type)]
pub struct StagedUpdate {
    pub version: String,
    pub file: String,
    pub replacement: Option<FixtureReplacement>,
    pub installer_started: bool,
}

pub fn isolated_root(app: &tauri::AppHandle) -> Result<std::path::PathBuf, UpdateError> {
    if !cfg!(debug_assertions) || std::env::var_os("AGENTDECK_TEST_ROOT").is_none() {
        return Err(SourceUnavailable);
    }
    let dir = crate::commands::data_dir(app).map_err(|_| SourceUnavailable)?;
    crate::backup::check(&dir).map_err(|_| SourceIo)?;
    Ok(dir)
}

fn read(path: &Path, limit: u64) -> Result<Vec<u8>, UpdateError> {
    let mut options = fs::File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT);
    }
    let file = options.open(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            SourceUnavailable
        } else {
            SourceIo
        }
    })?;
    let meta = file.metadata().map_err(|_| SourceIo)?;
    if !meta.is_file() || meta.is_symlink() {
        return Err(SourceIo);
    }
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_REPARSE_POINT, GetFileInformationByHandle,
        };
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // The open file owns the handle and info is writable for the duration of the call.
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
            || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || info.nNumberOfLinks != 1
        {
            return Err(SourceIo);
        }
    }
    if meta.len() > limit {
        return Err(SourceTooLarge);
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| SourceIo)?;
    if bytes.len() as u64 > limit {
        return Err(SourceTooLarge);
    }
    Ok(bytes)
}

fn manifest(root: &Path, current: &Version) -> Result<Manifest, UpdateError> {
    authenticate(
        &read(&root.join("update.json"), 4096)?,
        current,
        &FIXTURE_KEY,
    )
}
// Public key for the synthetic fixture only. Private key discarded.
const FIXTURE_KEY: [u8; 32] = [
    88, 35, 66, 29, 129, 0, 117, 96, 130, 89, 22, 3, 65, 168, 234, 111, 154, 1, 226, 25, 99, 158,
    42, 175, 127, 207, 74, 4, 62, 5, 151, 108,
];

fn authenticate(bytes: &[u8], current: &Version, key: &[u8; 32]) -> Result<Manifest, UpdateError> {
    let m: Manifest = serde_json::from_slice(bytes).map_err(|_| InvalidManifest)?;
    let version = Version::parse(&m.version).map_err(|_| InvalidManifest)?;
    verify_manifest(&m, key)?;
    if m.sha256.len() != 64
        || !m
            .sha256
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(InvalidManifest);
    }
    if !version.cmp_precedence(current).is_gt() {
        return Err(NoUpgrade);
    }
    Ok(m)
}

pub fn check(
    root: Result<std::path::PathBuf, UpdateError>,
    current: &Version,
) -> Result<UpdateCheck, UpdateError> {
    let result = root.and_then(|dir| manifest(&dir, current));
    checked(result, current)
}
fn checked(
    result: Result<Manifest, UpdateError>,
    current: &Version,
) -> Result<UpdateCheck, UpdateError> {
    let current = current.to_string();
    match result {
        Err(SourceUnavailable) => Ok(UpdateCheck::Offline { current }),
        Err(NoUpgrade) => Ok(UpdateCheck::Current { current }),
        Ok(m) => Ok(UpdateCheck::Available {
            current,
            version: m.version,
        }),
        Err(e) => Err(e),
    }
}

fn signed_message(m: &Manifest) -> String {
    format!("AgentDeck/update/v1\n{}\n{}", m.version, m.sha256)
}

fn verify_manifest(m: &Manifest, key: &[u8; 32]) -> Result<(), UpdateError> {
    let signature = m.signature.as_deref().ok_or(MissingSignature)?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(signed_message(m).as_bytes(), signature)
        .map_err(|_| InvalidSignature)
}

fn verified(
    root: &Path,
    current: &Version,
    layout: Option<FixtureLayout>,
) -> Result<(AppUpdatePreview, Vec<u8>, Option<Target>), UpdateError> {
    let m = manifest(root, current)?;
    let message = signed_message(&m);
    let bytes = read(&root.join("update.bin"), PAYLOAD_LIMIT)?;
    if bytes.is_empty() || digest(&bytes) != m.sha256 {
        return Err(IntegrityMismatch);
    }
    let target = layout
        .map(|layout| Target::open(root, layout))
        .transpose()?;
    let revision = match &target {
        Some(target) => digest(
            format!(
                "{message}\n{}\n{}",
                target.preview.target, target.preview.previous_sha256
            )
            .as_bytes(),
        ),
        None => digest(message.as_bytes()),
    };
    let fixture = target.as_ref().map(|target| target.preview.clone());
    Ok((
        AppUpdatePreview {
            version: m.version,
            sha256: m.sha256,
            bytes: bytes.len() as u32,
            revision,
            fixture,
            installer: false,
        },
        bytes,
        target,
    ))
}

pub fn preview(
    root: &Path,
    current: &Version,
    layout: Option<FixtureLayout>,
) -> Result<AppUpdatePreview, UpdateError> {
    Ok(verified(root, current, layout)?.0)
}

fn write_verified(
    temp: io::Result<tempfile::NamedTempFile>,
    bytes: &[u8],
) -> io::Result<tempfile::NamedTempFile> {
    let mut temp = temp?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    if read(temp.path(), bytes.len() as u64).ok().as_deref() != Some(bytes) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(temp)
}

pub fn stage(
    root: &Path,
    current: &Version,
    revision: &str,
    layout: Option<FixtureLayout>,
) -> Result<StagedUpdate, UpdateError> {
    let (preview, bytes, target) = verified(root, current, layout)?;
    if preview.revision != revision {
        return Err(PreviewChanged);
    }
    if preview
        .fixture
        .as_ref()
        .is_some_and(|fixture| fixture.previous_sha256 == preview.sha256)
    {
        return Err(AlreadyStaged);
    }
    let file = format!("staged-{}.bin", preview.sha256);
    // Replacement uses the same verified bytes as staging, without trusting a path
    // to a previously staged file. Leave the verified stage available after a failure.
    let temp =
        write_verified(tempfile::NamedTempFile::new_in(root), &bytes).map_err(|_| StageFailed)?;
    match temp.persist_noclobber(root.join(&file)) {
        Ok(_) => {}
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists => {
            if target.is_none() {
                return Err(AlreadyStaged);
            }
            if read(&root.join(&file), PAYLOAD_LIMIT)? != bytes {
                return Err(IntegrityMismatch);
            }
        }
        Err(_) => return Err(StageFailed),
    }
    let replacement = target.map(|target| target.replace(&bytes)).transpose()?;
    Ok(StagedUpdate {
        version: preview.version,
        file,
        replacement,
        installer_started: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIXTURE: &str = r#"{"version":"0.2.0","sha256":"91a8489d702d41c865eda197a4879a48e4858328a4c61d2bb01119a8c2907a79","signature":[191,54,0,163,90,201,164,2,68,251,156,153,91,60,131,177,130,172,74,38,112,173,178,141,214,19,223,33,108,73,79,169,9,161,31,145,40,139,227,74,122,22,66,140,130,30,125,247,205,63,15,218,114,9,18,45,186,165,139,53,65,128,138,2]}"#;
    #[test]
    fn offline_upgrade_and_no_downgrade() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let current = Version::new(0, 1, 0);
        assert!(matches!(
            check(Ok(root.into()), &current),
            Ok(UpdateCheck::Offline { .. })
        ));
        fs::write(root.join("update.json"), FIXTURE).unwrap();
        assert!(matches!(
            check(Ok(root.into()), &current),
            Ok(UpdateCheck::Available { .. })
        ));
        assert_eq!(
            preview(root, &Version::new(0, 2, 0), None).unwrap_err(),
            NoUpgrade
        );
    }
    #[test]
    fn distinguish_invalid_offline_and_io() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let m = root.join("update.json");
        let current = Version::new(0, 2, 0);
        let check_here = || check(Ok(root.into()), &current);
        fs::write(&m, "{").unwrap();
        assert_eq!(check_here().unwrap_err(), InvalidManifest);
        fs::write(&m, FIXTURE.replace("0.2.0", "0.2.0-rc.1")).unwrap();
        assert_eq!(check_here().unwrap_err(), InvalidSignature);
        fs::write(&m, FIXTURE).unwrap();
        assert!(matches!(check_here(), Ok(UpdateCheck::Current { .. })));
        fs::write(&m, FIXTURE.replace("0.2.0", "0.2.1-beta.1")).unwrap();
        assert_eq!(check_here().unwrap_err(), InvalidSignature);
        fs::write(&m, [0; 4097]).unwrap();
        assert_eq!(check_here().unwrap_err(), SourceTooLarge);
        fs::remove_file(&m).unwrap();
        fs::create_dir(&m).unwrap();
        assert_eq!(check_here().unwrap_err(), SourceIo);
        #[cfg(windows)]
        {
            fs::remove_dir(&m).unwrap();
            let other = tempfile::tempdir().unwrap();
            junction::create(other.path(), &m).unwrap();
            assert_eq!(check_here().unwrap_err(), SourceIo);
            fs::remove_dir(&m).unwrap();
        }
    }
    #[test]
    fn signed_fixture_and_revalidation() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let current = Version::new(0, 1, 0);
        let bin = root.join("update.bin");
        let manifest = root.join("update.json");
        fs::write(&manifest, FIXTURE).unwrap();
        let payload = b"controlled offline payload";
        fs::write(&bin, payload).unwrap();
        let preview = preview(root, &current, None).unwrap();
        let apply = || stage(root, &current, &preview.revision, None);
        assert_eq!(
            stage(root, &current, "stale", None).unwrap_err(),
            PreviewChanged
        );
        fs::File::create(&bin)
            .unwrap()
            .set_len(256 * 1024 * 1024 + 1)
            .unwrap();
        assert_eq!(apply().unwrap_err(), SourceTooLarge);
        fs::write(&bin, "modified").unwrap();
        assert_eq!(apply().unwrap_err(), IntegrityMismatch);
        fs::write(&bin, payload).unwrap();
        fs::write(&manifest, FIXTURE.replace("0.2.0", "9.9.9")).unwrap();
        assert_eq!(apply().unwrap_err(), InvalidSignature);
        fs::write(&manifest, r#"{"version":"0.2.0","sha256":"abc"}"#).unwrap();
        assert_eq!(apply().unwrap_err(), MissingSignature);
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
        fs::write(&manifest, FIXTURE).unwrap();
        let dest = root.join(apply().unwrap().file);
        assert_eq!(fs::read(&dest).unwrap(), payload);
        fs::write(&dest, "existing").unwrap();
        assert_eq!(apply().unwrap_err(), AlreadyStaged);
        fs::write(&manifest, FIXTURE.replace("191,54", "192,54")).unwrap();
        assert_eq!(apply().unwrap_err(), InvalidSignature);
        assert_eq!(fs::read(dest).unwrap(), b"existing");
    }
    #[test]
    #[cfg(windows)]
    fn replace_both_fixture_layouts_with_backup_and_reject_target_drift() {
        for layout in [FixtureLayout::Installed, FixtureLayout::Portable] {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let current = Version::new(0, 1, 0);
            let target_dir = root.join(layout.directory());
            let target = target_dir.join("AgentDeck.exe");
            fs::create_dir(&target_dir).unwrap();
            let neighbor = target_dir.join("settings.json");
            fs::write(&neighbor, b"fixture sentinel").unwrap();
            fs::write(&target, b"old fixture").unwrap();
            fs::write(root.join("update.json"), FIXTURE).unwrap();
            let payload = b"controlled offline payload";
            fs::write(root.join("update.bin"), payload).unwrap();

            let verified = preview(root, &current, Some(layout)).unwrap();
            assert_eq!(
                verified.fixture.unwrap().previous_sha256,
                digest(b"old fixture")
            );
            fs::write(&target, b"changed fixture").unwrap();
            assert_eq!(
                stage(root, &current, &verified.revision, Some(layout)).unwrap_err(),
                PreviewChanged
            );
            assert_eq!(fs::read_dir(&target_dir).unwrap().count(), 2);
            assert_eq!(fs::read(&target).unwrap(), b"changed fixture");

            let verified = preview(root, &current, Some(layout)).unwrap();
            fs::write(
                root.join("update.json"),
                FIXTURE.replace("191,54", "192,54"),
            )
            .unwrap();
            assert_eq!(
                stage(root, &current, &verified.revision, Some(layout)).unwrap_err(),
                InvalidSignature
            );
            assert_eq!(fs::read_dir(&target_dir).unwrap().count(), 2);
            assert_eq!(fs::read(&target).unwrap(), b"changed fixture");
            fs::write(root.join("update.json"), FIXTURE).unwrap();

            let applied = stage(root, &current, &verified.revision, Some(layout)).unwrap();
            let replacement = applied.replacement.unwrap();
            assert_eq!(root.join(replacement.target), target);
            assert_eq!(
                fs::read(root.join(replacement.backup)).unwrap(),
                b"changed fixture"
            );
            assert_eq!(fs::read(&target).unwrap(), payload);
            assert_eq!(fs::read(&neighbor).unwrap(), b"fixture sentinel");
            assert_eq!(fs::read(root.join(applied.file)).unwrap(), payload);
            let updated = preview(root, &current, Some(layout)).unwrap();
            assert_eq!(
                stage(root, &current, &updated.revision, Some(layout)).unwrap_err(),
                AlreadyStaged
            );
        }
    }
    #[test]
    #[cfg(windows)]
    fn locked_fixture_preserves_old_bytes_and_can_retry_verified_stage() {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let current = Version::new(0, 1, 0);
        let layout = Some(FixtureLayout::Installed);
        let target_dir = root.join("installed");
        fs::create_dir(&target_dir).unwrap();
        let target = target_dir.join("AgentDeck.exe");
        fs::write(&target, b"old fixture").unwrap();
        fs::write(root.join("update.json"), FIXTURE).unwrap();
        fs::write(root.join("update.bin"), b"controlled offline payload").unwrap();
        let verified = preview(root, &current, layout).unwrap();
        let lock = fs::File::options()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&target)
            .unwrap();
        assert_eq!(
            stage(root, &current, &verified.revision, layout).unwrap_err(),
            FixtureReplaceFailed
        );
        assert_eq!(fs::read(&target).unwrap(), b"old fixture");
        assert_eq!(fs::read_dir(&target_dir).unwrap().count(), 1);
        drop(lock);

        let staged = root.join(format!("staged-{}.bin", verified.sha256));
        fs::write(&staged, b"foreign stage").unwrap();
        assert_eq!(
            stage(root, &current, &verified.revision, layout).unwrap_err(),
            IntegrityMismatch
        );
        assert_eq!(fs::read(&staged).unwrap(), b"foreign stage");
        assert_eq!(fs::read(&target).unwrap(), b"old fixture");
        fs::write(staged, b"controlled offline payload").unwrap();
        assert!(
            stage(root, &current, &verified.revision, layout)
                .unwrap()
                .replacement
                .is_some()
        );
    }
    #[test]
    #[cfg(windows)]
    fn fixture_rejects_junction_and_hard_link() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let root = dir.path();
        let current = Version::new(0, 1, 0);
        let layout = Some(FixtureLayout::Portable);
        let target_dir = root.join("portable");
        let foreign = outside.path().join("AgentDeck.exe");
        fs::write(&foreign, b"outside fixture").unwrap();
        fs::write(root.join("update.json"), FIXTURE).unwrap();
        fs::write(root.join("update.bin"), b"controlled offline payload").unwrap();
        junction::create(outside.path(), &target_dir).unwrap();
        assert_eq!(
            preview(root, &current, layout).unwrap_err(),
            FixtureUnavailable
        );
        fs::remove_dir(&target_dir).unwrap();
        fs::create_dir(&target_dir).unwrap();
        fs::hard_link(&foreign, target_dir.join("AgentDeck.exe")).unwrap();
        assert_eq!(
            preview(root, &current, layout).unwrap_err(),
            FixtureUnavailable
        );
        assert_eq!(fs::read(&foreign).unwrap(), b"outside fixture");
    }
}
