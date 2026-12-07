//! Declarative native extension surfaces. The application owns widgets,
//! layout and effects; plugins supply bounded text or an existing command.
use crate::commands::{CommandToken, MenuTarget};
use crate::services::Tone;
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    ComposerFooter { channel: Id },
    MemberListHeader { guild: Id },
    MessageHover { channel: Id, message: Id },
    MessageHeader { channel: Id, message: Id },
    MessageAccessory { channel: Id, message: Id },
    ProfileBadges { user: Id, guild: Option<Id> },
    RailTop,
    RailBottom,
}
impl Surface {
    pub fn target(self) -> MenuTarget {
        match self {
            Self::ComposerFooter { channel } => MenuTarget::Channel(channel),
            Self::MemberListHeader { guild } => MenuTarget::Guild(guild),
            Self::MessageHover { channel, message }
            | Self::MessageHeader { channel, message }
            | Self::MessageAccessory { channel, message } => {
                MenuTarget::Message { channel, message }
            }
            Self::ProfileBadges { user, guild } => MenuTarget::Profile { user, guild },
            Self::RailTop | Self::RailBottom => MenuTarget::Global,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceItem {
    Label {
        id: &'static str,
        text: String,
        tone: Tone,
    },
    Button {
        id: &'static str,
        command: &'static str,
    },
    /// A local-only badge, always rendered with visible local attribution.
    Badge {
        id: &'static str,
        text: String,
        tooltip: String,
    },
}
impl SurfaceItem {
    pub(crate) fn id(&self) -> &'static str {
        match self {
            Self::Label { id, .. } | Self::Button { id, .. } | Self::Badge { id, .. } => id,
        }
    }
    pub(crate) fn valid(&self) -> bool {
        let id = self.id();
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
            && match self {
                Self::Label { text, .. } => {
                    !text.is_empty() && text.len() <= 256 && !text.chars().any(char::is_control)
                }
                Self::Button { command, .. } => !command.is_empty() && command.len() <= 64,
                Self::Badge { text, tooltip, .. } => {
                    !text.is_empty()
                        && text.len() <= 64
                        && !text.chars().any(char::is_control)
                        && !tooltip.is_empty()
                        && tooltip.len() <= 256
                        && !tooltip.chars().any(char::is_control)
                }
            }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RenderedItem {
    Label {
        plugin: &'static str,
        id: &'static str,
        text: String,
        tone: Tone,
    },
    Button {
        plugin: &'static str,
        id: &'static str,
        token: CommandToken,
    },
    Badge {
        plugin: &'static str,
        id: &'static str,
        text: String,
        tooltip: String,
    },
}
