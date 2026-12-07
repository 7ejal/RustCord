//! User-mediated native requests. No paths, OS handles, raw REST or credentials.
use crate::{commands::MenuTarget, services::Capability};
use discord::model::Id;
use std::time::Instant;

pub const MAX_FILE_BYTES: usize = 16 * 1024;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    ImportText {
        tag: String,
    },
    ExportText {
        tag: String,
        text: String,
    },
    NavigateChannel {
        channel: Id,
    },
    /// Public metadata only. No authentication, search query or arbitrary host.
    GitHubRepository {
        tag: &'static str,
        owner: String,
        repository: String,
    },
}
fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
}
fn repository_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s != "."
        && s != ".."
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}
impl Request {
    pub fn capability(&self) -> Capability {
        match self {
            Self::ImportText { .. } => Capability::UserFileImport,
            Self::ExportText { .. } => Capability::UserFileExport,
            Self::NavigateChannel { .. } => Capability::Navigate,
            Self::GitHubRepository { .. } => Capability::ExternalHttp,
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::ImportText { tag } => identifier(tag),
            Self::ExportText { tag, text } => identifier(tag) && text.len() <= MAX_FILE_BYTES,
            Self::NavigateChannel { channel } => channel.0 != 0,
            Self::GitHubRepository {
                tag,
                owner,
                repository,
            } => identifier(tag) && identifier(owner) && repository_name(repository),
        }
    }
    pub fn tag(&self) -> &str {
        match self {
            Self::ImportText { tag } | Self::ExportText { tag, .. } => tag,
            Self::GitHubRepository { tag, .. } => tag,
            Self::NavigateChannel { .. } => "navigation",
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::ImportText{..}=>"Choose a UTF-8 text or JSON file (up to 16 KiB) to share with this plugin.".into(),
            Self::ExportText{text,..}=>format!("Choose a new text file to export {} bytes. Existing files are never replaced.",text.len()),
            Self::NavigateChannel{..}=>"Open a currently visible channel.".into(),
            Self::GitHubRepository{owner,repository,..}=>format!("Request public metadata from https://api.github.com/repos/{owner}/{repository} (no authentication)."),
        }
    }
}
#[derive(Debug)]
pub struct Approval {
    pub(crate) index: usize,
    pub(crate) account: u64,
    pub(crate) activation: u64,
    pub(crate) target: MenuTarget,
    pub(crate) request: Request,
    pub(crate) expires: Instant,
}
impl Approval {
    pub fn request(&self) -> &Request {
        &self.request
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultValue {
    Imported(String),
    Exported,
    Navigated,
    Cancelled,
    Unavailable,
    Failed,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Result {
    pub tag: String,
    pub value: ResultValue,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requests_are_bounded_and_provider_paths_are_not_arbitrary() {
        assert!(Request::ImportText {
            tag: "sample".into()
        }
        .valid());
        assert!(!Request::ExportText {
            tag: "sample".into(),
            text: "x".repeat(MAX_FILE_BYTES + 1)
        }
        .valid());
        assert!(!Request::GitHubRepository {
            tag: "sample",
            owner: "../private".into(),
            repository: "repo".into()
        }
        .valid());
        assert!(Request::GitHubRepository {
            tag: "sample",
            owner: "example".into(),
            repository: "repo.rs".into()
        }
        .valid());
    }
}
