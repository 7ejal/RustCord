//! Native host capabilities and bounded actions. Compiled Rust plugins are
//! trusted code; these checks protect SDK operations, not arbitrary Rust.
use discord::model::Id;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    ClipboardWrite,
    LocalNotification,
    ExternalBrowser,
    AccountStorage,
    LocalPreferenceWrite,
    UserFileImport,
    UserFileExport,
    Navigate,
    ExternalHttp,
    LocalDialog,
    WindowAttention,
    DesktopNotification,
}
impl Capability {
    pub const fn label(self) -> &'static str {
        match self {
            Self::LocalNotification => "Display local plugin notifications",
            Self::ClipboardWrite => "Copy text to clipboard",
            Self::ExternalBrowser => "Open external links (may share selected content)",
            Self::AccountStorage => "Save account-scoped plugin data",
            Self::LocalPreferenceWrite => "Request confirmed local display preference changes",
            Self::UserFileImport => "Import a user-selected text file",
            Self::UserFileExport => "Export text to a user-selected new file",
            Self::Navigate => "Navigate to an authorized channel",
            Self::ExternalHttp => "Request public metadata from reviewed HTTPS providers",
            Self::LocalDialog => "Show a user-confirmed local dialog",
            Self::WindowAttention => "Request attention for the RustCord window",
            Self::DesktopNotification => "Request a user-approved OS notification",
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
/// Deliberately restricted to ordinary local display preferences. No account,
/// security, notification, privacy or entitlement overrides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalPreference {
    Hour24,
    ReducedMotion,
}
impl LocalPreference {
    pub fn label(self) -> &'static str {
        match self {
            Self::Hour24 => "24-hour timestamps",
            Self::ReducedMotion => "Reduced motion",
        }
    }
    pub fn read(self, prefs: crate::views::ClientPreferencesView) -> bool {
        match self {
            Self::Hour24 => prefs.hour24,
            Self::ReducedMotion => prefs.reduced_motion,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreferenceChange {
    pub key: LocalPreference,
    pub value: bool,
}

/// Host-only, one-use approval ticket: not a direct settings mutation.
#[derive(Debug, PartialEq, Eq)]
pub struct PreferenceApproval {
    pub(crate) index: usize,
    pub(crate) account: u64,
    pub(crate) activation: u64,
    pub(crate) target: crate::commands::MenuTarget,
    pub(crate) change: PreferenceChange,
    pub(crate) previous: bool,
    pub(crate) expires: std::time::Instant,
}
impl PreferenceApproval {
    pub fn change(&self) -> PreferenceChange {
        self.change
    }
    pub fn previous(&self) -> bool {
        self.previous
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostAction {
    CopyText(String),
    Notify(String),
    RequestPreference(PreferenceChange),
    Desktop(crate::desktop::Request),
    OpenUrl(String),
}
impl HostAction {
    pub fn capability(&self) -> Capability {
        match self {
            Self::Notify(_) => Capability::LocalNotification,
            Self::RequestPreference(_) => Capability::LocalPreferenceWrite,
            Self::Desktop(r) => r.capability(),
            Self::CopyText(_) => Capability::ClipboardWrite,
            Self::OpenUrl(_) => Capability::ExternalBrowser,
        }
    }
    pub(crate) fn validate(&self) -> bool {
        match self {
            Self::RequestPreference(_) => true,
            Self::Desktop(r) => r.valid(),
            Self::Notify(text) => {
                !text.trim().is_empty() && text.len() <= 256 && !text.chars().any(char::is_control)
            }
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

/// Native extension slots for shared presentation policies. The host owns
/// rendering and all effects on Discord state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountSurface {
    MemberList,
    GuildTooltip,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformSurface {
    Message,
    UserList,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiRequest {
    MemberCount(CountSurface),
    PlatformIndicators(PlatformSurface),
    TypingDots { muted: bool, selected: bool },
    RelationshipFilter,
    AgeRestrictedBadge { nsfw: bool },
    VoiceDuration { seconds: u64 },
    RailReadAll,
    ActivitySharingToggle,
    MessageSelection,
    ExternalLinkPrompt,
    RelativeTimeRounding,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UiContribution {
    Show,
    PlatformIcons { colored: bool },
    HideRelationships { blocked: bool, ignored: bool },
    Text(String),
    Selection { include_authors: bool },
    SkipLinkPrompt,
    FloorRelativeTime,
}
impl UiRequest {
    pub(crate) fn accepts(self, value: &UiContribution) -> bool {
        match (self, value) {
            (Self::MessageSelection, UiContribution::Selection { .. })
            | (Self::ExternalLinkPrompt, UiContribution::SkipLinkPrompt)
            | (Self::RelativeTimeRounding, UiContribution::FloorRelativeTime) => true,
            (Self::PlatformIndicators(_), UiContribution::PlatformIcons { .. })
            | (Self::RelationshipFilter, UiContribution::HideRelationships { .. }) => true,
            (Self::VoiceDuration { .. }, UiContribution::Text(text)) => {
                !text.is_empty() && text.len() <= 256
            }
            (
                Self::MemberCount(_)
                | Self::TypingDots { .. }
                | Self::AgeRestrictedBadge { .. }
                | Self::RailReadAll
                | Self::ActivitySharingToggle,
                UiContribution::Show,
            ) => true,
            _ => false,
        }
    }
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
