use super::{GithubContentLimit, GithubRequestFailed, Media, Result};
use crate::https::{Client, Error};

fn convert(error: Error) -> crate::library::LibraryError {
    match error {
        Error::Request(status) => GithubRequestFailed(status),
        Error::Limit => GithubContentLimit,
    }
}
pub(super) fn connect() -> Result<Client> {
    Client::new("api.github.com").map_err(convert)
}
pub(super) fn get(client: &Client, path: &str, media: Media, limit: usize) -> Result<Vec<u8>> {
    let headers = match media {
        Media::Json => {
            "Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2026-03-10\r\n"
        }
        Media::Blob => {
            "Accept: application/vnd.github.raw+json\r\nX-GitHub-Api-Version: 2026-03-10\r\n"
        }
    };
    client.get(path, headers, limit).map_err(convert)
}
