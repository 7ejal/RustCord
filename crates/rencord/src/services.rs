//! Native host capabilities and bounded actions. Compiled Rust plugins are
//! trusted code; these checks protect SDK operations, not arbitrary Rust.
use discord::model::Id;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ClipboardWrite,
    ExternalBrowser,
    AccountStorage,
}
impl Capability {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ClipboardWrite => "Copy text to clipboard",
            Self::ExternalBrowser => "Open external links (may share selected content)",
            Self::AccountStorage => "Save account-scoped plugin data",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserCommand {
    pub id: &'static str,
    pub label: &'static str,
    pub capability: Capability,
}

/// Only the host supplies a user it is already displaying; plugins cannot
/// request arbitrary user lookups with this command interface.
#[derive(Clone, Copy, Debug)]
pub struct UserTarget {
    pub user: Id,
    pub guild: Option<Id>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostAction {
    CopyText(String),
    OpenUrl(String),
}
impl HostAction {
    pub fn capability(&self) -> Capability {
        match self {
            Self::CopyText(_) => Capability::ClipboardWrite,
            Self::OpenUrl(_) => Capability::ExternalBrowser,
        }
    }
    pub(crate) fn validate(&self) -> bool {
        match self {
            Self::CopyText(text) => text.len() <= 64 * 1024,
            Self::OpenUrl(text) => {
                if text.len() > 64 * 1024 || text.chars().any(char::is_control) {
                    return false;
                }
                url::Url::parse(text).is_ok_and(|url| {
                    url.scheme() == "https"
                        && url.host_str().is_some()
                        && url.username().is_empty()
                        && url.password().is_none()
                })
            }
        }
    }
}

/// Names and output are intentionally data-only; rendering remains native.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Muted,
    Normal,
    Caution,
    Warning,
    Danger,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerLabel {
    pub text: String,
    pub tone: Tone,
}
#[derive(Clone, Copy)]
pub struct ComposerView<'a> {
    pub text: &'a str,
    pub selected: Option<&'a str>,
    pub limit: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_actions_require_normal_https_urls() {
        assert!(HostAction::OpenUrl("https://example.org/path".into()).validate());
        for bad in [
            "file:///tmp/data",
            "http://example.org",
            "javascript:alert(1)",
            "https://user:secret@example.org",
            "https://example.org/\n",
        ] {
            assert!(!HostAction::OpenUrl(bad.into()).validate());
        }
        assert!(!HostAction::CopyText("x".repeat(65537)).validate());
    }
}
