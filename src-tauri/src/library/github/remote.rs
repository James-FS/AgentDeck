use super::{GithubSource, LibraryError::*, Result, sha, valid};
use serde::{Deserialize, de::DeserializeOwned};
use std::{collections::BTreeMap, fs, path::Path};
use tempfile::TempDir;

#[cfg(windows)]
mod https;

const METADATA_LIMIT: usize = 4 * 1024 * 1024;
const CONTENT_LIMIT: usize = 16 * 1024 * 1024;
const ENTRIES_LIMIT: usize = 256;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Media {
    Json,
    Blob,
}

#[derive(Deserialize)]
struct ObjectId {
    sha: String,
}

#[derive(Deserialize)]
struct Commit {
    sha: String,
    tree: ObjectId,
}

#[derive(Deserialize)]
struct Tree {
    sha: String,
    truncated: bool,
    tree: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    path: String,
    mode: String,
    #[serde(rename = "type")]
    kind: String,
    sha: String,
    size: Option<usize>,
}

fn json<T: DeserializeOwned>(
    get: &mut impl FnMut(&str, Media, usize) -> Result<Vec<u8>>,
    path: &str,
) -> Result<T> {
    let bytes = get(path, Media::Json, METADATA_LIMIT)?;
    serde_json::from_slice(&bytes).map_err(|_| InvalidPackage)
}

fn tree(
    get: &mut impl FnMut(&str, Media, usize) -> Result<Vec<u8>>,
    prefix: &str,
    id: &str,
    recursive: bool,
) -> Result<Vec<Entry>> {
    if !sha(id) {
        return Err(InvalidPackage);
    }
    let query = if recursive { "?recursive=1" } else { "" };
    let reply: Tree = json(get, &format!("{prefix}/git/trees/{id}{query}"))?;
    if reply.sha != id {
        return Err(InvalidPackage);
    }
    if reply.truncated {
        return Err(GithubContentLimit);
    }
    Ok(reply.tree)
}

fn plan(entries: Vec<Entry>) -> Result<BTreeMap<String, Entry>> {
    if entries.len() > ENTRIES_LIMIT {
        return Err(GithubContentLimit);
    }
    let mut paths = BTreeMap::new();
    let mut bytes = 0usize;
    for entry in entries {
        if !sha(&entry.sha) {
            return Err(InvalidPackage);
        }
        for segment in entry.path.split('/') {
            // Dot-prefixed manifests are allowed. Git metadata and unsafe Windows names are not.
            if segment.eq_ignore_ascii_case(".git") {
                return Err(UnsafePath);
            }
            valid(segment.strip_prefix('.').unwrap_or(segment))?;
        }
        match (entry.kind.as_str(), entry.mode.as_str(), entry.size) {
            ("tree", "040000", None) => (),
            ("blob", "100644" | "100755", Some(size)) => {
                bytes = bytes.checked_add(size).ok_or(GithubContentLimit)?;
                if bytes > CONTENT_LIMIT {
                    return Err(GithubContentLimit);
                }
            }
            _ => return Err(UnsafePath),
        }
        if paths.insert(entry.path.to_lowercase(), entry).is_some() {
            return Err(UnsafePath);
        }
    }
    for entry in paths.values() {
        if let Some((parent, _)) = entry.path.rsplit_once('/')
            && !paths
                .get(&parent.to_lowercase())
                .is_some_and(|dir| dir.kind == "tree" && dir.path == parent)
        {
            return Err(UnsafePath);
        }
    }
    Ok(paths)
}

fn download_with(
    source: &mut GithubSource,
    mut get: impl FnMut(&str, Media, usize) -> Result<Vec<u8>>,
) -> Result<TempDir> {
    // resolve() validates and normalizes the repository and optional commit before issuing requests.
    let repo = source.repo.strip_prefix("https://github.com/").unwrap();
    let prefix = format!("/repos/{repo}");
    let requested = if source.commit.is_empty() {
        let mut latest: Vec<ObjectId> = json(&mut get, &format!("{prefix}/commits?per_page=1"))?;
        let head = latest.pop().ok_or(NotFound)?;
        if !latest.is_empty() || !sha(&head.sha) {
            return Err(InvalidPackage);
        }
        head.sha
    } else {
        source.commit.clone()
    };
    let commit: Commit = json(&mut get, &format!("{prefix}/git/commits/{requested}"))?;
    if commit.sha != requested {
        return Err(InvalidPackage);
    }
    let mut tree_id = commit.tree.sha;
    for component in source.subpath.split('/').filter(|part| !part.is_empty()) {
        let entries = tree(&mut get, &prefix, &tree_id, false)?;
        let mut matching = entries.into_iter().filter(|entry| entry.path == component);
        let child = matching.next().ok_or(NotFound)?;
        if child.kind != "tree" || child.mode != "040000" || matching.next().is_some() {
            return Err(UnsafePath);
        }
        tree_id = child.sha;
    }
    let paths = plan(tree(&mut get, &prefix, &tree_id, true)?)?;
    let stage = tempfile::tempdir()?;
    for entry in paths.into_values() {
        let path = stage.path().join(Path::new(&entry.path));
        if entry.kind == "tree" {
            fs::create_dir(path)?;
        } else {
            let size = entry.size.unwrap();
            let data = get(
                &format!("{prefix}/git/blobs/{}", entry.sha),
                Media::Blob,
                size,
            )?;
            if data.len() != size || data.starts_with(b"version https://git-lfs.github.com/spec/v1")
            {
                return Err(InvalidPackage);
            }
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .and_then(|mut file| std::io::Write::write_all(&mut file, &data))?;
        }
    }
    source.commit = requested;
    Ok(stage)
}

#[cfg(windows)]
pub(super) fn download(source: &mut GithubSource) -> Result<TempDir> {
    let client = https::connect()?;
    download_with(source, |path, media, limit| {
        https::get(&client, path, media, limit)
    })
}

#[cfg(not(windows))]
pub(super) fn download(_: &mut GithubSource) -> Result<TempDir> {
    Err(UnsupportedNetworkTransport)
}

#[cfg(test)]
mod tests;
