//! Borrowed domain data, without raw gateway objects or authenticated URLs.
use discord::model::Id;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UserDetails<'a> {
    pub id: Id,
    pub display_name: &'a str,
    pub avatar_hash: Option<&'a str>,
    pub bot: bool,
    pub public_flags: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildDetails<'a> {
    pub id: Id,
    pub icon_hash: Option<&'a str>,
    pub owner: Option<Id>,
    pub member_count: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelDetails<'a> {
    pub parent: Option<Id>,
    pub topic: Option<&'a str>,
    pub nsfw: bool,
    pub archived: bool,
    pub locked: bool,
    pub slowmode_seconds: u32,
    pub muted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageDetails<'a> {
    pub timestamp: &'a str,
    pub edited_timestamp: Option<&'a str>,
    pub kind: u8,
    pub pinned: bool,
    /// Only when the reference resolves to an authorized loaded message.
    pub reply: Option<(Id, Id)>,
    pub attachment_count: usize,
    pub reaction_count: usize,
    pub embed_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachmentView<'a> {
    pub id: Id,
    pub filename: &'a str,
    pub content_type: Option<&'a str>,
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub description: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReactionView<'a> {
    pub emoji: Option<Id>,
    pub name: Option<&'a str>,
    pub animated: bool,
    pub count: u32,
    pub reacted_by_me: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceParticipantView {
    pub user: Id,
    pub muted: bool,
    pub deafened: bool,
    pub streaming: bool,
    pub video: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingView<'a> {
    pub user: Id,
    pub display_name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActivityView<'a> {
    pub kind: u8,
    pub name: &'a str,
    pub state: Option<&'a str>,
    pub details: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileView<'a> {
    pub user: Id,
    pub guild: Option<Id>,
    pub bio: Option<&'a str>,
    pub pronouns: Option<&'a str>,
    pub banner_hash: Option<&'a str>,
    pub accent_color: Option<u32>,
    pub badge_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProfileBadgeView<'a> {
    pub id: &'a str,
    pub description: &'a str,
    pub icon_hash: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotificationPreferencesView {
    pub channel_muted: bool,
    pub guild_muted: bool,
    pub override_level: Option<u8>,
    pub pinned_dm: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientPreferencesView {
    pub reduced_motion: bool,
    /// Configured local contrast preference (not OS-effective theme).
    pub high_contrast: bool,
    pub hour24: bool,
    pub spellcheck: bool,
    pub desktop_notifications: bool,
    pub streamer_mode: bool,
}
/// Effective native theme values, after user theme and accessibility resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ThemeView {
    pub light: bool,
    pub background: [u8; 4],
    pub panel: [u8; 4],
    pub text: [u8; 4],
    pub muted: [u8; 4],
    pub accent: [u8; 4],
    pub danger: [u8; 4],
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub chat_font_px: u8,
    pub density: u8,
}
impl ThemeView {
    pub fn revision(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraftView<'a> {
    pub channel: Id,
    pub text: &'a str,
    pub reply: Option<Id>,
    pub upload_count: usize,
}
/// UTF-8 byte offsets into the exact current native draft. Never exposes
/// another editor or a selection that is no longer valid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DraftSelectionView {
    pub channel: Id,
    pub start_byte: usize,
    pub end_byte: usize,
}
impl DraftSelectionView {
    pub fn from_chars(channel: Id, text: &str, a: usize, b: usize) -> Option<Self> {
        let (lo, hi) = (a.min(b), a.max(b));
        if lo == hi {
            return None;
        }
        let mut offsets = text
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(text.len()));
        let start_byte = offsets.nth(lo)?;
        let end_byte = offsets.nth(hi - lo - 1)?;
        Some(Self {
            channel,
            start_byte,
            end_byte,
        })
    }
    pub fn selected<'a>(&self, draft: DraftView<'a>) -> Option<&'a str> {
        if draft.channel != self.channel || self.start_byte >= self.end_byte {
            return None;
        }
        draft.text.get(self.start_byte..self.end_byte)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PublicConnectionView<'a> {
    pub kind: &'a str,
    pub name: &'a str,
    pub verified: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThreadView<'a> {
    pub channel: Id,
    pub parent: Id,
    pub archived: bool,
    pub locked: bool,
    pub joined: bool,
    pub message_count: Option<u32>,
    pub created_at: Option<&'a str>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EmbedView<'a> {
    pub kind: Option<&'a str>,
    pub title: Option<&'a str>,
    pub description: Option<&'a str>,
    pub image_size: Option<(u32, u32)>,
    pub video_size: Option<(u32, u32)>,
    pub field_count: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnVoiceView {
    pub channel: Id,
    pub connected: bool,
    pub muted: bool,
    pub deafened: bool,
}
/// Offset pagination for small ordered collections (reactions, badges, etc).
/// Offsets are not stable across mutations. The host rechecks authorization.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IndexPage {
    pub offset: usize,
    pub limit: usize,
}
impl IndexPage {
    pub fn collect<T>(self, values: impl IntoIterator<Item = T>) -> Vec<T> {
        values
            .into_iter()
            .skip(self.offset)
            .take(self.limit.min(crate::query::MAX_PAGE_SIZE))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_pages_cap_items_and_handle_large_offsets() {
        assert_eq!(
            IndexPage {
                offset: 2,
                limit: 2
            }
            .collect(0..5),
            vec![2, 3]
        );
        assert_eq!(
            IndexPage {
                offset: 0,
                limit: usize::MAX
            }
            .collect(0..200)
            .len(),
            100
        );
        assert!(IndexPage {
            offset: usize::MAX,
            limit: 100
        }
        .collect(0..2)
        .is_empty());
    }
}

/// Read-only metadata; location and attendee identities are not exposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledEventView<'a> {
    pub id: Id,
    pub guild: Id,
    pub channel: Option<Id>,
    pub name: &'a str,
    pub description: Option<&'a str>,
    pub starts_at: &'a str,
    pub ends_at: Option<&'a str>,
    pub status: u8,
    pub kind: u8,
    pub user_count: Option<u32>,
}

#[cfg(test)]
mod draft_selection_tests {
    use super::*;
    #[test]
    fn selection_uses_valid_utf8_byte_boundaries() {
        let text = "a😀بz";
        let draft = DraftView {
            channel: Id(1),
            text,
            reply: None,
            upload_count: 0,
        };
        let sel = DraftSelectionView::from_chars(Id(1), text, 3, 1).unwrap();
        assert_eq!(sel.selected(draft), Some("😀ب"));
        assert!(DraftSelectionView::from_chars(Id(1), text, 1, 5).is_none());
        assert!(DraftSelectionView {
            channel: Id(1),
            start_byte: 2,
            end_byte: 5
        }
        .selected(draft)
        .is_none());
        assert!(DraftSelectionView {
            channel: Id(2),
            ..sel
        }
        .selected(draft)
        .is_none());
    }
}
