use super::*;
use crate::https::{Client, Error};
use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};

fn configuration(host: Option<&str>, key: Option<&str>) -> Result<[u8; 32], UpdateError> {
    if host.is_none() && key.is_none() {
        return Err(SourceUnavailable);
    }
    let host = host.ok_or(InvalidManifest)?;
    if !host.contains('.')
        || host.len() > 253
        || host.split('.').any(|part| {
            part.is_empty()
                || part.len() > 63
                || part.starts_with('-')
                || part.ends_with('-')
                || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return Err(InvalidManifest);
    }
    let hex = key
        .filter(|k| k.len() == 64 && k.is_ascii())
        .ok_or(InvalidManifest)?;
    let mut public = [0u8; 32];
    for (i, byte) in public.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).map_err(|_| InvalidManifest)?;
    }
    if public == FIXTURE_KEY || public == [0; 32] {
        return Err(InvalidManifest);
    }
    Ok(public)
}
fn transport(e: Error) -> UpdateError {
    match e {
        Error::Limit => SourceTooLarge,
        Error::Request(_) => SourceIo,
    }
}
fn feed(current: &Version) -> Result<(Manifest, Client), UpdateError> {
    let host = option_env!("AGENTDECK_UPDATE_HOST");
    let key = configuration(host, option_env!("AGENTDECK_UPDATE_PUBLIC_KEY"))?;
    let client = Client::new(host.unwrap()).map_err(transport)?;
    let bytes = client
        .get("/update.json", "Accept: application/json\r\n", 4096)
        .map_err(transport)?;
    Ok((authenticate(&bytes, current, &key)?, client))
}
pub fn check(current: &Version) -> Result<UpdateCheck, UpdateError> {
    checked(feed(current).map(|(m, _)| m), current)
}

fn prepare(
    manifest: Manifest,
    bytes: Vec<u8>,
    target: &Path,
) -> Result<(AppUpdatePreview, Vec<u8>, String), UpdateError> {
    if bytes.is_empty() || digest(&bytes) != manifest.sha256 {
        return Err(IntegrityMismatch);
    }
    if target.file_name() != Some(std::ffi::OsStr::new("AgentDeck.exe")) {
        return Err(StageFailed);
    }
    crate::backup::check(target).map_err(|_| StageFailed)?;
    let previous = digest(&read(target, PAYLOAD_LIMIT)?);
    let revision = digest(format!("{}\n{previous}", signed_message(&manifest)).as_bytes());
    Ok((
        AppUpdatePreview {
            version: manifest.version,
            sha256: manifest.sha256,
            bytes: bytes.len() as u32,
            revision,
            fixture: None,
            installer: true,
        },
        bytes,
        previous,
    ))
}
fn download(
    current: &Version,
    target: &Path,
) -> Result<(AppUpdatePreview, Vec<u8>, String), UpdateError> {
    let (m, client) = feed(current)?;
    let bytes = client
        .get(
            "/update.bin",
            "Accept: application/octet-stream\r\n",
            PAYLOAD_LIMIT as usize,
        )
        .map_err(transport)?;
    prepare(m, bytes, target)
}
pub fn preview(current: &Version) -> Result<AppUpdatePreview, UpdateError> {
    Ok(download(current, &std::env::current_exe().map_err(|_| StageFailed)?)?.0)
}

pub fn confirm(current: &Version, revision: &str) -> Result<StagedUpdate, UpdateError> {
    let target = std::env::current_exe().map_err(|_| StageFailed)?;
    let (preview, bytes, previous) = download(current, &target)?;
    if preview.revision != revision {
        return Err(PreviewChanged);
    }
    let dir = target.parent().unwrap();
    let temp = write_verified(
        tempfile::Builder::new()
            .prefix("AgentDeck-update-")
            .suffix(".exe")
            .tempfile_in(dir),
        &bytes,
    )
    .map_err(|_| StageFailed)?;
    let path = temp.into_temp_path();
    // No write/delete sharing from the final digest check through CreateProcess.
    let lock = fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&path)
        .map_err(|_| StageFailed)?;
    if read(&path, PAYLOAD_LIMIT)? != bytes {
        return Err(IntegrityMismatch);
    }
    let file = path.file_name().unwrap().to_string_lossy().into_owned();
    std::process::Command::new(&path)
        .arg("--update")
        .arg(std::process::id().to_string())
        .arg(previous)
        .arg(&preview.version)
        .current_dir(dir)
        .creation_flags(0x08000000)
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|_| StageFailed)?;
    drop(lock);
    path.keep().map_err(|_| StageFailed)?;
    Ok(StagedUpdate {
        version: preview.version,
        file,
        replacement: None,
        installer_started: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::{
        rand::SystemRandom,
        signature::{Ed25519KeyPair, KeyPair},
    };
    #[test]
    fn production_trust_is_separate_and_bound_to_the_installed_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("AgentDeck.exe");
        fs::write(&path, b"v1").unwrap();
        let rng = SystemRandom::new();
        let pair =
            Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref())
                .unwrap();
        let hex = |key: &[u8]| key.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let host = Some("updates.example.invalid");
        assert_eq!(configuration(None, None), Err(SourceUnavailable));
        assert_eq!(
            configuration(host, Some(&hex(&FIXTURE_KEY))),
            Err(InvalidManifest)
        );
        assert_eq!(
            configuration(
                Some("u@other.invalid/path"),
                Some(&hex(pair.public_key().as_ref()))
            ),
            Err(InvalidManifest)
        );
        let key = configuration(host, Some(&hex(pair.public_key().as_ref()))).unwrap();
        let payload = b"signed installer fixture";
        let hash = digest(payload);
        let msg = format!("AgentDeck/update/v1\n0.2.0\n{hash}");
        let bytes=serde_json::to_vec(&serde_json::json!({"version":"0.2.0","sha256":hash,"signature":pair.sign(msg.as_bytes()).as_ref()})).unwrap();
        let current = Version::new(0, 1, 0);
        assert!(matches!(
            authenticate(&bytes, &current, &FIXTURE_KEY),
            Err(InvalidSignature)
        ));
        let signed = || authenticate(&bytes, &current, &key).unwrap();
        assert_eq!(
            prepare(signed(), vec![0], &path).unwrap_err(),
            IntegrityMismatch
        );
        let first = prepare(signed(), payload.to_vec(), &path).unwrap().0;
        assert!(first.installer);
        fs::write(&path, b"drift").unwrap();
        assert_ne!(
            prepare(signed(), payload.to_vec(), &path)
                .unwrap()
                .0
                .revision,
            first.revision
        );
    }
}
