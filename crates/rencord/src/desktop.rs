//! User-mediated native requests. No paths, OS handles, raw REST or credentials.
use crate::{commands::MenuTarget, services::Capability};
use discord::model::Id;
use std::time::Instant;

pub const MAX_FILE_BYTES: usize = 16 * 1024;
/// Dialog contents are ordinary local text, not authentication or privileged
/// prompts. The host controls origin, buttons, dimensions and cancellation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    Confirm {
        message: String,
    },
    Text {
        message: String,
        initial: String,
        max_bytes: usize,
    },
}
impl Dialog {
    pub fn valid(&self) -> bool {
        let message = match self {
            Self::Confirm { message } | Self::Text { message, .. } => message,
        };
        if message.trim().is_empty() || message.len() > 512 || message.chars().any(char::is_control)
        {
            return false;
        }
        match self {
            Self::Confirm { .. } => true,
            Self::Text {
                initial, max_bytes, ..
            } => {
                (1..=1024).contains(max_bytes)
                    && initial.len() <= *max_bytes
                    && !initial.chars().any(char::is_control)
            }
        }
    }
    pub fn message(&self) -> &str {
        match self {
            Self::Confirm { message } | Self::Text { message, .. } => message,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    Dialog {
        tag: String,
        dialog: Dialog,
    },
    WindowAttention {
        tag: String,
    },
    OsNotification {
        tag: &'static str,
        text: String,
    },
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
            Self::Dialog { .. } => Capability::LocalDialog,
            Self::WindowAttention { .. } => Capability::WindowAttention,
            Self::OsNotification { .. } => Capability::DesktopNotification,
            Self::ImportText { .. } => Capability::UserFileImport,
            Self::ExportText { .. } => Capability::UserFileExport,
            Self::NavigateChannel { .. } => Capability::Navigate,
            Self::GitHubRepository { .. } => Capability::ExternalHttp,
        }
    }
    pub fn valid(&self) -> bool {
        match self {
            Self::Dialog { tag, dialog } => identifier(tag) && dialog.valid(),
            Self::WindowAttention { tag } => identifier(tag),
            Self::OsNotification { tag, text } => {
                identifier(tag)
                    && !text.trim().is_empty()
                    && text.len() <= 256
                    && !text.chars().any(char::is_control)
            }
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
            Self::Dialog { tag, .. }
            | Self::WindowAttention { tag }
            | Self::ImportText { tag }
            | Self::ExportText { tag, .. } => tag,
            Self::GitHubRepository { tag, .. } | Self::OsNotification { tag, .. } => tag,
            Self::NavigateChannel { .. } => "navigation",
        }
    }
    pub fn description(&self) -> String {
        match self {
            Self::Dialog{dialog,..}=>dialog.message().to_owned(),
            Self::WindowAttention{..}=>"Request a standard notification indication on the RustCord window or taskbar.".into(),
            Self::OsNotification{text,..}=>format!("Show this local notification in the operating system: {text}"),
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
    Confirmed,
    Text(String),
    AttentionRequested,
    Imported(String),
    Exported,
    Navigated,
    Cancelled,
    Unavailable,
    Failed,
}
impl Request {
    pub(crate) fn accepts(&self, result: &ResultValue) -> bool {
        match (self, result) {
            (_, ResultValue::Cancelled | ResultValue::Unavailable | ResultValue::Failed) => true,
            (
                Self::Dialog {
                    dialog: Dialog::Confirm { .. },
                    ..
                },
                ResultValue::Confirmed,
            ) => true,
            (
                Self::Dialog {
                    dialog: Dialog::Text { max_bytes, .. },
                    ..
                },
                ResultValue::Text(text),
            ) => text.len() <= *max_bytes && !text.chars().any(char::is_control),
            (Self::WindowAttention { .. }, ResultValue::AttentionRequested) => true,
            (Self::ImportText { .. }, ResultValue::Imported(text)) => text.len() <= MAX_FILE_BYTES,
            (Self::ExportText { .. }, ResultValue::Exported)
            | (Self::NavigateChannel { .. }, ResultValue::Navigated) => true,
            _ => false,
        }
    }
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

#[cfg(test)]
mod dialog_tests {
    use super::*;
    #[test]
    fn dialog_results_match_request_and_bounds() {
        let r = Request::Dialog {
            tag: "local".into(),
            dialog: Dialog::Text {
                message: "Ordinary text".into(),
                initial: "x".into(),
                max_bytes: 4,
            },
        };
        assert!(r.valid());
        assert!(r.accepts(&ResultValue::Text("😀".into())));
        assert!(!r.accepts(&ResultValue::Text("😀x".into())));
        assert!(!r.accepts(&ResultValue::Text("x\ny".into())));
        assert!(!r.accepts(&ResultValue::Confirmed));
        assert!(r.accepts(&ResultValue::Cancelled));
    }
}
