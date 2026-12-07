//! Declarative native extension surfaces. The application owns widgets,
//! layout and effects; plugins supply bounded text or an existing command.
use crate::commands::{CommandToken, MenuTarget};
use crate::services::Tone;
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    ComposerFooter {
        channel: Id,
    },
    /// Compact command-only native toolbar, inside the composer frame.
    ComposerToolbar {
        channel: Id,
    },
    MemberListHeader {
        guild: Id,
    },
    MessageHover {
        channel: Id,
        message: Id,
    },
    MessageHeader {
        channel: Id,
        message: Id,
    },
    MessageAccessory {
        channel: Id,
        message: Id,
    },
    ProfileBadges {
        user: Id,
        guild: Option<Id>,
    },
    RailTop,
    RailBottom,
    MemberRow {
        guild: Id,
        user: Id,
    },
    FriendRow {
        user: Id,
    },
    GroupMemberRow {
        channel: Id,
        user: Id,
    },
    DmRow {
        channel: Id,
    },
    ChannelSidebar {
        channel: Id,
    },
    VoicePanel {
        channel: Id,
    },
    SearchPanel {
        channel: Id,
    },
    Forum {
        channel: Id,
    },
    SettingsPanel,
    StatusPanel,
    AttachmentFooter {
        channel: Id,
        message: Id,
        attachment: Id,
    },
    ReactionFooter {
        channel: Id,
        message: Id,
    },
}
impl Surface {
    pub fn target(self) -> MenuTarget {
        match self {
            Self::ComposerFooter { channel } => MenuTarget::Channel(channel),
            Self::ComposerToolbar { channel } => MenuTarget::Composer(channel),
            Self::MemberListHeader { guild } => MenuTarget::Guild(guild),
            Self::MessageHover { channel, message }
            | Self::MessageHeader { channel, message }
            | Self::MessageAccessory { channel, message } => {
                MenuTarget::Message { channel, message }
            }
            Self::ProfileBadges { user, guild } => MenuTarget::Profile { user, guild },
            Self::MemberRow { guild, user } => MenuTarget::Member { guild, user },
            Self::FriendRow { user } | Self::GroupMemberRow { user, .. } => MenuTarget::User(user),
            Self::DmRow { channel }
            | Self::ChannelSidebar { channel }
            | Self::VoicePanel { channel }
            | Self::SearchPanel { channel }
            | Self::Forum { channel } => MenuTarget::Channel(channel),
            Self::AttachmentFooter {
                channel,
                message,
                attachment,
            } => MenuTarget::Attachment {
                channel,
                message,
                attachment,
            },
            Self::ReactionFooter { channel, message } => MenuTarget::Message { channel, message },
            Self::RailTop | Self::RailBottom | Self::SettingsPanel | Self::StatusPanel => {
                MenuTarget::Global
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Info,
    Check,
    Clock,
    Star,
    Copy,
    Link,
}
impl IconKind {
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Info => "ⓘ",
            Self::Check => "✓",
            Self::Clock => "◷",
            Self::Star => "☆",
            Self::Copy => "▣",
            Self::Link => "↗",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Toggle { previous: bool },
    Text { max_bytes: usize },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetValue {
    Toggle(bool),
    Text(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetToken {
    pub(crate) command: CommandToken,
    pub(crate) surface: Surface,
    pub(crate) id: &'static str,
    pub(crate) kind: InputKind,
    pub(crate) revision: u64,
}
impl WidgetToken {
    pub fn identity(self) -> (usize, u64, u64, u64) {
        (
            self.command.index,
            self.command.account,
            self.command.generation,
            self.revision,
        )
    }
    pub fn valid_value(self, value: &WidgetValue) -> bool {
        match (self.kind, value) {
            (InputKind::Toggle { previous }, WidgetValue::Toggle(v)) => previous != *v,
            (InputKind::Text { max_bytes }, WidgetValue::Text(v)) => {
                v.len() <= max_bytes && !v.chars().any(char::is_control)
            }
            _ => false,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Interaction {
    Command(CommandToken),
    Input {
        token: WidgetToken,
        value: WidgetValue,
    },
}
fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.chars().any(char::is_control)
}

/// Style choices affect only a plugin's own native label. No raw colors,
/// host widget mutation, global style sheet or critical prompt overrides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelSize {
    Small,
    Normal,
    Large,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LabelStyle {
    pub tone: Tone,
    pub size: LabelSize,
    pub strong: bool,
    pub monospace: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SurfaceItem {
    StyledLabel {
        id: &'static str,
        text: String,
        style: LabelStyle,
    },
    Label {
        id: &'static str,
        text: String,
        tone: Tone,
    },
    Button {
        id: &'static str,
        command: &'static str,
    },
    Group {
        id: &'static str,
        label: String,
    },
    Separator {
        id: &'static str,
    },
    Icon {
        id: &'static str,
        icon: IconKind,
        tooltip: String,
        command: Option<&'static str>,
    },
    Link {
        id: &'static str,
        command: &'static str,
    },
    Toggle {
        id: &'static str,
        label: String,
        checked: bool,
        command: &'static str,
    },
    TextField {
        id: &'static str,
        label: String,
        value: String,
        max_bytes: usize,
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
            Self::Label { id, .. }
            | Self::StyledLabel { id, .. }
            | Self::Button { id, .. }
            | Self::Badge { id, .. }
            | Self::Group { id, .. }
            | Self::Separator { id }
            | Self::Icon { id, .. }
            | Self::Link { id, .. }
            | Self::Toggle { id, .. }
            | Self::TextField { id, .. } => id,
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
                Self::Label { text, .. } | Self::StyledLabel { text, .. } => {
                    !text.is_empty() && text.len() <= 256 && !text.chars().any(char::is_control)
                }
                Self::Button { command, .. } => !command.is_empty() && command.len() <= 64,
                Self::Group { label, .. } => valid_text(label, 128),
                Self::Separator { .. } => true,
                Self::Icon {
                    tooltip, command, ..
                } => valid_text(tooltip, 256) && command.is_none_or(crate::descriptor::valid_id),
                Self::Link { command, .. } => crate::descriptor::valid_id(command),
                Self::Toggle { label, command, .. } => {
                    valid_text(label, 128) && crate::descriptor::valid_id(command)
                }
                Self::TextField {
                    label,
                    value,
                    max_bytes,
                    command,
                    ..
                } => {
                    valid_text(label, 128)
                        && (1..=4096).contains(max_bytes)
                        && value.len() <= *max_bytes
                        && !value.chars().any(char::is_control)
                        && crate::descriptor::valid_id(command)
                }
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
    StyledLabel {
        plugin: &'static str,
        id: &'static str,
        text: String,
        style: LabelStyle,
    },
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
    Group {
        plugin: &'static str,
        id: &'static str,
        label: String,
    },
    Separator {
        plugin: &'static str,
        id: &'static str,
    },
    Icon {
        plugin: &'static str,
        id: &'static str,
        icon: IconKind,
        tooltip: String,
        token: Option<CommandToken>,
    },
    Link {
        plugin: &'static str,
        id: &'static str,
        token: CommandToken,
    },
    Toggle {
        plugin: &'static str,
        id: &'static str,
        label: String,
        checked: bool,
        token: WidgetToken,
    },
    TextField {
        plugin: &'static str,
        id: &'static str,
        label: String,
        value: String,
        max_bytes: usize,
        token: WidgetToken,
    },
    Badge {
        plugin: &'static str,
        id: &'static str,
        text: String,
        tooltip: String,
    },
}
