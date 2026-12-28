use super::*;
use std::collections::BTreeMap;

mod remote;
#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq)]
pub struct GithubSource {
    pub repo: String,
    pub subpath: String,
    pub commit: String,
}
#[derive(Serialize, Deserialize, Type, Clone)]
pub struct GithubCandidate {
    pub source: GithubSource,
    /// Explicit local snapshot. Commit metadata is provided by the caller, not verified remotely.
    pub snapshot: Option<PathBuf>,
}
#[derive(Serialize, Type, Debug)]
pub struct ImportPreview {
    pub source: GithubSource,
    kind: String,
    pub version: String,
    pub local_snapshot: bool,
}
#[derive(Serialize, Deserialize, Type, PartialEq, Debug, Clone)]
pub enum FileDelta {
    Added(String),
    Removed(String),
    Modified(String),
}
#[derive(Serialize, Deserialize, Type, PartialEq, Debug, Clone)]
pub struct UpdatePreview {
    pub item_id: String,
    current: GithubSource,
    pub target: GithubSource,
    local_snapshot: bool,
    before: String,
    after: String,
    pub changes: Vec<FileDelta>,
    pub distributions: Vec<String>,
}
fn sha(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse(input: &GithubSource) -> Result<GithubSource> {
    let path = input
        .repo
        .strip_prefix("https://github.com/")
        .ok_or(InvalidPackage)?;
    let mut parts = path.trim_end_matches('/').splitn(5, '/');
    let owner = parts.next().ok_or(InvalidPackage)?;
    let name = parts.next().ok_or(InvalidPackage)?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    if owner.is_empty()
        || owner.len() > 39
        || owner.starts_with('-')
        || owner.ends_with('-')
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || name.starts_with('-')
        || !name.is_ascii()
    {
        return Err(InvalidPackage);
    }
    valid(name)?;
    let mut commit = input.commit.to_ascii_lowercase();
    let mut subpath = input.subpath.clone();
    if let Some(marker) = parts.next() {
        let pinned = parts
            .next()
            .filter(|part| sha(part))
            .ok_or(InvalidPackage)?;
        let selected = parts.next().unwrap_or("");
        if marker != "tree"
            || !commit.is_empty() && !commit.eq_ignore_ascii_case(pinned)
            || !subpath.is_empty() && subpath != selected
        {
            return Err(InvalidPackage);
        }
        commit = pinned.to_ascii_lowercase();
        subpath = selected.into();
    }
    if !commit.is_empty() && !sha(&commit) {
        return Err(InvalidPackage);
    }
    if !subpath.is_empty() {
        for part in subpath.split('/') {
            valid(part)?;
            if part.starts_with('-') {
                return Err(UnsafePath);
            }
        }
    }
    Ok(GithubSource {
        repo: format!("https://github.com/{owner}/{name}"),
        subpath,
        commit,
    })
}

pub struct Prepared {
    source: GithubSource,
    path: PathBuf,
    _download: Option<tempfile::TempDir>,
}

impl Prepared {
    fn local_snapshot(&self) -> bool {
        self._download.is_none()
    }

    fn origin(&self) -> Result<String> {
        let mut origin = serde_json::to_value(&self.source).map_err(|_| InvalidPackage)?;
        origin["transport"] = if self.local_snapshot() {
            "LocalSnapshot"
        } else {
            "GithubHttps"
        }
        .into();
        Ok(origin.to_string())
    }

    fn import_token(&self, version: &str) -> Result<String> {
        let input = serde_json::to_vec(&(&self.source, self.local_snapshot(), version))
            .map_err(|_| InvalidPackage)?;
        Ok(resources::digest(&input))
    }
}

pub fn prepare(c: &GithubCandidate, allow_network: bool, resolve_head: bool) -> Result<Prepared> {
    prepare_with(c, allow_network, resolve_head, remote::download)
}

fn prepare_with(
    c: &GithubCandidate,
    allow_network: bool,
    resolve_head: bool,
    download: impl FnOnce(&mut GithubSource) -> Result<tempfile::TempDir>,
) -> Result<Prepared> {
    let mut source = parse(&c.source)?;
    if let Some(root) = &c.snapshot {
        if !sha(&source.commit) {
            return Err(InvalidPackage);
        }
        check(root)?;
        let mut path = root.canonicalize()?;
        let base = path.clone();
        if !source.subpath.is_empty() {
            for part in source.subpath.split('/') {
                path.push(part);
                check(&path)?;
            }
        }
        let path = path.canonicalize()?;
        if !path.starts_with(base) {
            return Err(UnsafePath);
        }
        Ok(Prepared {
            source,
            path,
            _download: None,
        })
    } else {
        if !allow_network {
            return Err(UnsupportedNetworkTransport);
        }
        if !resolve_head && source.commit.is_empty() {
            return Err(InvalidPackage);
        }
        let download = download(&mut source)?;
        let path = download.path().canonicalize()?;
        Ok(Prepared {
            source,
            path,
            _download: Some(download),
        })
    }
}

pub fn preview(c: &Prepared) -> Result<ImportPreview> {
    let version = tree(&c.path, None, false)?;
    Ok(ImportPreview {
        source: c.source.clone(),
        kind: kind(&c.path)?.into(),
        version: c.import_token(&version)?,
        local_snapshot: c.local_snapshot(),
    })
}

pub fn import(db: &mut Connection, c: &Prepared, expected: &str) -> Result<LibraryItem> {
    let version = tree(&c.path, None, false)?;
    if !sha(&c.source.commit) || c.import_token(&version)? != expected {
        return Err(TargetDrift);
    }
    let planned = root(db)?;
    let parent = planned.parent().ok_or(UnsafePath)?.canonicalize()?;
    let library = parent.join(planned.file_name().ok_or(UnsafePath)?);
    if parent.starts_with(&c.path) || c.path.starts_with(library) {
        return Err(UnsafePath);
    }
    let tmp = std::env::temp_dir().canonicalize()?;
    if tmp.starts_with(&c.path) {
        return Err(UnsafePath);
    }
    let stage = tempfile::tempdir_in(tmp)?;
    let staged = stage.path().join("snapshot");
    if copy(&c.path, &staged, false)? != version {
        return Err(TargetDrift);
    }
    let name = if c.source.subpath.is_empty() {
        c.source.repo.rsplit('/').next().unwrap()
    } else {
        c.source.subpath.rsplit('/').next().unwrap()
    };
    mutate(db, |tx| {
        let i = insert(tx, name, Some(&staged), &c.origin()?)?;
        if i.version != version {
            return Err(TargetDrift);
        }
        Ok(i)
    })
}
fn files(root: &Path, p: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    check(p)?;
    for entry in p.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        check(&path)?;
        let name = text(path.strip_prefix(root).map_err(|_| UnsafePath)?)?.replace('\\', "/");
        if entry.file_type()?.is_dir() {
            out.insert(format!("{name}/"), String::new());
            files(root, &path, out)?
        } else if entry.file_type()?.is_file() {
            out.insert(name, resources::digest(&fs::read(path)?));
        } else {
            return Err(UnsafePath);
        }
    }
    Ok(())
}
pub fn update_preview(db: &Connection, id: &str, c: &Prepared) -> Result<UpdatePreview> {
    let i = item(db, id)?;
    let current: GithubSource = serde_json::from_str(&i.origin).map_err(|_| Unsupported)?;
    if !parse(&current)?.repo.eq_ignore_ascii_case(&c.source.repo)
        || current.subpath != c.source.subpath
    {
        return Err(InvalidPackage);
    }
    let old = source(db, &i)?;
    let new = &c.path;
    if kind(new)? != i.kind || new.starts_with(&old) || old.starts_with(new) {
        return Err(InvalidPackage);
    }
    let before = tree(&old, None, false)?;
    let after = tree(new, None, false)?;
    let (mut a, mut b) = (BTreeMap::new(), BTreeMap::new());
    files(&old, &old, &mut a)?;
    files(new, new, &mut b)?;
    let mut changes = vec![];
    for (name, hash) in a {
        match b.remove(&name) {
            None => changes.push(FileDelta::Removed(name)),
            Some(other) if other != hash => changes.push(FileDelta::Modified(name)),
            _ => (),
        }
    }
    changes.extend(b.into_keys().map(FileDelta::Added));
    let distributions = affected(db, id)?;
    Ok(UpdatePreview {
        item_id: id.into(),
        current,
        target: c.source.clone(),
        local_snapshot: c.local_snapshot(),
        before,
        after,
        changes,
        distributions,
    })
}
fn affected(db: &Connection, id: &str) -> Result<Vec<String>> {
    let mut rows = db.prepare("SELECT * FROM distributions WHERE library_item_id=? ORDER BY id")?;
    rows.query_map([id], dist_row)?
        .map(|row| {
            let distribution = row?;
            let (source, entry) = validate_link(db, &distribution)?;
            if !points(&entry, &source)? {
                return Err(TargetDrift);
            }
            Ok(distribution.id)
        })
        .collect()
}

pub fn apply(
    db: &mut Connection,
    c: &Prepared,
    preview: &UpdatePreview,
    confirm: bool,
) -> Result<String> {
    apply_checked(db, c, preview, confirm, |p, hash| {
        Ok(tree(p, None, false)? == hash)
    })
}
pub(super) fn apply_checked(
    db: &mut Connection,
    c: &Prepared,
    preview: &UpdatePreview,
    confirm: bool,
    verify: fn(&Path, &str) -> Result<bool>,
) -> Result<String> {
    if !confirm {
        return Err(ConfirmationRequired);
    }
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let id = &preview.item_id;
    if update_preview(&tx, id, c)? != *preview {
        return Err(TargetDrift);
    }
    let i = item(&tx, id)?;
    let src = source(&tx, &i)?;
    let (op, _, hash) = archive(&tx, &src)?;
    if hash != preview.before {
        return Err(TargetDrift);
    }
    let staging = tempfile::Builder::new()
        .prefix(&format!(".github-update-{op}-"))
        .tempdir_in(src.parent().ok_or(UnsafePath)?)?;
    let stage = staging.path().join("candidate");
    if copy(&c.path, &stage, false)? != preview.after || kind(&stage)? != i.kind {
        return Err(TargetDrift);
    }
    let identity = identity(&stage)?;
    let saved = staging.path().join("original");
    if tree(&src, None, false)? != hash
        || super::identity(&src)? != i.identity
        || affected(&tx, id)? != preview.distributions
    {
        return Err(TargetDrift);
    }
    fs::rename(&src, &saved)?;
    let mut installed = false;
    let change = (|| -> Result<()> {
        if tree(&saved, None, false)? != hash {
            return Err(TargetDrift);
        }
        fs::rename(&stage, &src)?;
        installed = true;
        if !verify(&src, &preview.after)? || super::identity(&src)? != identity {
            return Err(TargetDrift);
        }
        tx.execute(
            "UPDATE library_items SET origin=?,identity=?,version=? WHERE id=?",
            params![c.origin()?, identity, preview.after, id],
        )?;
        audit(&tx, &op, id, "github-update", &hash, &preview.after)?;
        tx.commit()?;
        Ok(())
    })();
    if let Err(e) = change {
        if installed
            && (super::identity(&src).as_ref() != Ok(&identity)
                || tree(&src, None, false).as_ref() != Ok(&preview.after)
                || fs::rename(&src, &stage).is_err())
        {
            let _preserved = staging.keep();
            return Err(RecoveryRequired(op));
        }
        if fs::rename(saved, &src).is_err() {
            let _preserved = staging.keep();
            return Err(RecoveryRequired(op));
        }
        staging.close().map_err(|_| RecoveryRequired(op))?;
        return Err(e);
    }
    staging.close().map_err(|_| RecoveryRequired(op.clone()))?;
    resources::refresh_registered(db).map_err(|_| RefreshFailed)?;
    Ok(op)
}
