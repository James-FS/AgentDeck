use std::{
    fs, io,
    path::{Path, PathBuf},
};
pub fn location(db: &rusqlite::Connection) -> io::Result<PathBuf> {
    Ok(Path::new(db.path().ok_or(io::ErrorKind::InvalidInput)?)
        .parent()
        .ok_or(io::ErrorKind::InvalidInput)?
        .join("backups"))
}
pub fn root(db: &rusqlite::Connection) -> io::Result<PathBuf> {
    let dir = location(db)?;
    if !dir.try_exists()? {
        fs::create_dir(&dir)?;
    }
    check(&dir)?;
    if !dir.metadata()?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    protect(&dir)?;
    Ok(dir)
}
pub fn check(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    for item in path.ancestors() {
        let m = item.symlink_metadata()?;
        #[cfg(windows)]
        let link = {
            use std::os::windows::fs::MetadataExt;
            m.file_attributes() & 0x400 != 0
        };
        #[cfg(not(windows))]
        let link = m.is_symlink();
        if link {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

#[cfg(windows)]
pub(crate) fn open_pinned_directory(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_READ_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    };
    let directory = fs::File::options()
        .access_mode(FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)?;
    let metadata = directory.metadata()?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(directory)
}
#[cfg(unix)]
pub fn protect(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
        path,
        fs::Permissions::from_mode(if path.is_dir() { 0o700 } else { 0o600 }),
    )
}
#[cfg(windows)]
pub fn protect(path: &Path) -> io::Result<()> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr::null_mut};
    type Ptr = *mut c_void;
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn GetTokenInformation(token: Ptr, class: u32, data: Ptr, size: u32, used: *mut u32)
        -> i32;
        fn InitializeAcl(acl: Ptr, size: u32, rev: u32) -> i32;
        fn AddAccessAllowedAceEx(acl: Ptr, rev: u32, flags: u32, mask: u32, sid: Ptr) -> i32;
        fn SetNamedSecurityInfoW(
            name: *mut u16,
            kind: u32,
            info: u32,
            owner: Ptr,
            group: Ptr,
            acl: Ptr,
            sacl: Ptr,
        ) -> u32;
        fn GetNamedSecurityInfoW(
            name: *const u16,
            kind: u32,
            info: u32,
            owner: *mut Ptr,
            group: *mut Ptr,
            acl: *mut Ptr,
            sacl: *mut Ptr,
            sd: *mut Ptr,
        ) -> u32;
        fn GetSecurityDescriptorControl(sd: Ptr, control: *mut u16, revision: *mut u32) -> i32;
        fn GetAce(acl: Ptr, index: u32, ace: *mut Ptr) -> i32;
        fn EqualSid(a: Ptr, b: Ptr) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(p: Ptr) -> Ptr;
    }
    let mut name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let flags = if path.metadata()?.is_dir() { 3 } else { 0 };
    let mut token = [0usize; 128];
    let mut acl = [0usize; 128];
    let a = acl.as_mut_ptr().cast();
    let n = null_mut();
    // Current process token pseudo-handle. TOKEN_USER starts with SID_AND_ATTRIBUTES.
    // Keep aligned token/ACL buffers live until SetNamedSecurityInfoW returns.
    unsafe {
        if GetTokenInformation(
            -4isize as Ptr,
            1,
            token.as_mut_ptr().cast(),
            size_of_val(&token) as u32,
            &mut 0,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let sid = token[0] as Ptr;
        // Elevated tokens may create files owned by the token's default owner
        // group. Accept that owner and explicitly protect the object for the user.
        let (mut original_owner, mut descriptor) = (n, n);
        let rc = GetNamedSecurityInfoW(
            name.as_ptr(),
            1,
            1,
            &mut original_owner,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut descriptor,
        );
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc as i32));
        }
        let set_owner = EqualSid(original_owner, sid) == 0;
        if set_owner {
            let mut default_owner = [0usize; 128];
            if GetTokenInformation(
                -4isize as Ptr,
                4,
                default_owner.as_mut_ptr().cast(),
                size_of_val(&default_owner) as u32,
                &mut 0,
            ) == 0
            {
                let error = io::Error::last_os_error();
                LocalFree(descriptor);
                return Err(error);
            }
            if EqualSid(original_owner, default_owner[0] as Ptr) == 0 {
                LocalFree(descriptor);
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        LocalFree(descriptor);
        if InitializeAcl(a, size_of_val(&acl) as u32, 2) == 0
            || AddAccessAllowedAceEx(a, 2, flags, 0x1f01ff, sid) == 0
        {
            return Err(io::Error::last_os_error());
        }
        let info = 0x80000004 | u32::from(set_owner);
        let owner = if set_owner { sid } else { n };
        let rc = SetNamedSecurityInfoW(name.as_mut_ptr(), 1, info, owner, n, a, n);
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc as i32));
        }
        let (mut sd, mut actual, mut ace, mut owner) = (n, n, n, n);
        let rc = GetNamedSecurityInfoW(
            name.as_ptr(),
            1,
            5,
            &mut owner,
            null_mut(),
            &mut actual,
            null_mut(),
            &mut sd,
        );
        if rc != 0 {
            return Err(io::Error::from_raw_os_error(rc as i32));
        }
        // ACL.AceCount at offset 4; ACCESS_ALLOWED_ACE has header, mask, then SID.
        let mut control = 0;
        let valid = GetSecurityDescriptorControl(sd, &mut control, &mut 0) != 0
            && control & 0x1000 != 0
            && EqualSid(owner, sid) != 0
            && !actual.is_null()
            && *actual.cast::<u16>().add(2) == 1
            && GetAce(actual, 0, &mut ace) != 0
            && *ace.cast::<u16>() == (flags << 8) as u16
            && *ace.cast::<u32>().add(1) == 0x1f01ff
            && EqualSid(ace.byte_add(8), sid) != 0;
        LocalFree(sd);
        if !valid {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(())
}

#[cfg(windows)]
fn random_key() -> io::Result<[u8; 32]> {
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptGenRandom(
            provider: *mut std::ffi::c_void,
            bytes: *mut u8,
            len: u32,
            flags: u32,
        ) -> i32;
    }
    let mut bytes = [0; 32];
    // BCRYPT_USE_SYSTEM_PREFERRED_RNG with a null provider writes exactly 32 bytes.
    if unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 32, 2) } != 0 {
        return Err(io::Error::other("system RNG"));
    }
    Ok(bytes)
}
#[cfg(unix)]
fn random_key() -> io::Result<[u8; 32]> {
    use std::io::Read;
    let mut key = [0; 32];
    fs::File::open("/dev/urandom")?.read_exact(&mut key)?;
    Ok(key)
}
// A missing key must not be replaced while any persisted token depends on it.
pub fn has_tokens(db: &rusqlite::Connection) -> io::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM operations WHERE before_version LIKE 'v1:%'
 UNION ALL SELECT 1 FROM agents WHERE data->>'$.controls.version' LIKE 'v1:%'
 UNION ALL SELECT 1 FROM local_entries WHERE data->>'version' LIKE 'v1:%')",
        [],
        |r| r.get(0),
    )
    .map_err(io::Error::other)
}
pub fn token_key(db: &rusqlite::Connection) -> io::Result<[u8; 32]> {
    use std::io::Write;
    let path = root(db)?.join("version.key");
    if !path.try_exists()? {
        if has_tokens(db)? {
            return Err(io::ErrorKind::NotFound.into());
        }
        let key = random_key()?;
        let mut file = fs::File::create_new(&path)?;
        protect(&path)?;
        file.write_all(&key)?;
        file.sync_all()?;
        return Ok(key);
    }
    check(&path)?;
    protect(&path)?;
    read_key(path.parent().unwrap())
}
pub fn read_key(dir: &Path) -> io::Result<[u8; 32]> {
    let path = dir.join("version.key");
    check(&path)?;
    fs::read(path)?
        .try_into()
        .map_err(|_| io::ErrorKind::InvalidData.into())
}
/// HMAC-SHA256 (RFC 2104), fixed 32-byte key, 64-byte SHA-256 block.
pub fn version_token(key: &[u8; 32], bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut inner = [0x36; 64];
    let mut outer = [0x5c; 64];
    for (i, b) in key.iter().enumerate() {
        inner[i] ^= b;
        outer[i] ^= b;
    }
    let hash = Sha256::new()
        .chain_update(inner)
        .chain_update(bytes)
        .finalize();
    let mac = Sha256::new()
        .chain_update(outer)
        .chain_update(hash)
        .finalize();
    use std::fmt::Write;
    let mut out = String::from("v1:");
    for b in mac {
        write!(out, "{b:02x}").unwrap();
    }
    out
}
