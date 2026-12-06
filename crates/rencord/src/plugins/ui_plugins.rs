//! Vencord plugins that change what RustCord draws. Like MessageSelect,
//! the client does the work (it looks each up by its `*_ID`); the plugin
//! carries the switch, the settings and the small rules below.

use crate::{Plugin, PluginMeta, SettingDef};

pub const READ_ALL_ID: &str = "ReadAllNotificationsButton";
pub const SHOW_ME_YOUR_NAME_ID: &str = "ShowMeYourName";
pub const TYPING_INDICATOR_ID: &str = "TypingIndicator";
pub const CALL_TIMER_ID: &str = "CallTimer";

fn meta(id: &'static str, description: &'static str) -> PluginMeta {
    PluginMeta { id, name: id, description, authors: &["RustCord", "MidnightKingg"], vencord_equivalent: Some(id), default_enabled: false }
}

/// Vencord's ReadAllNotificationsButton: "Read All" under Home in the server
/// list, marking every server read at once.
pub struct ReadAllNotificationsButton;

impl Plugin for ReadAllNotificationsButton {
    fn meta(&self) -> PluginMeta {
        meta(READ_ALL_ID, "Adds a \"Read All\" button under Home in the server list: it marks every server as read at once.")
    }
}

/// Vencord's ShowMeYourName: a member's username beside their nickname in chat.
pub struct ShowMeYourName;

impl Plugin for ShowMeYourName {
    fn meta(&self) -> PluginMeta {
        meta(SHOW_ME_YOUR_NAME_ID, "Shows people's usernames in chat beside (or instead of) their nicknames.")
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::select(
            "mode",
            "Show",
            "Which names a message's author shows.",
            "user-nick",
            &[("user-nick", "Username (Nickname)"), ("nick-user", "Nickname (Username)"), ("user", "Username only")],
        )]
    }
}

/// The name a message shows and the one in brackets after it, for `mode`
/// ("user-nick", "nick-user" or "user"). The same name twice shows once.
pub fn shown_names(mode: &str, nick: &str, username: &str) -> (String, Option<String>) {
    if username.is_empty() || nick.eq_ignore_ascii_case(username) {
        return (nick.to_string(), None);
    }
    match mode {
        "nick-user" => (nick.to_string(), Some(username.to_string())),
        "user" => (username.to_string(), None),
        _ => (username.to_string(), Some(nick.to_string())),
    }
}

/// Vencord's TypingIndicator: dots beside a channel in the list while
/// someone types in it.
pub struct TypingIndicator;

impl Plugin for TypingIndicator {
    fn meta(&self) -> PluginMeta {
        meta(TYPING_INDICATOR_ID, "Shows typing dots beside a channel in the channel list while someone is typing in it.")
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool("includeMutedChannels", "Muted channels too", "Show the dots on channels you've muted.", false),
            SettingDef::bool("includeCurrentChannel", "The open channel too", "Show the dots on the channel you're looking at.", true),
        ]
    }
}

/// Vencord's CallTimer: "Connected for 1:02:03" under the channel in the
/// Voice Connected panel.
pub struct CallTimer;

impl Plugin for CallTimer {
    fn meta(&self) -> PluginMeta {
        meta(CALL_TIMER_ID, "Shows how long you've been in the call, under the channel in the Voice Connected panel.")
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::select("format", "Format", "How the time reads.", "stopwatch", &[("stopwatch", "Stopwatch (1:02:03)"), ("human", "Words (1h 2m 3s)")])]
    }
}

/// A call's length for CallTimer, as a stopwatch or in words.
pub fn call_time(secs: u64, words: bool) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    match (words, h) {
        (true, 0) if m == 0 => format!("{s}s"),
        (true, 0) => format!("{m}m {s}s"),
        (true, _) => format!("{h}h {m}m {s}s"),
        (false, 0) => format!("{m}:{s:02}"),
        (false, _) => format!("{h}:{m:02}:{s:02}"),
    }
}


pub const COPY_USER_URLS_ID: &str = "CopyUserURLs";
pub struct CopyUserURLs;
impl Plugin for CopyUserURLs {
    fn meta(&self) -> PluginMeta {
        meta(COPY_USER_URLS_ID, "Adds Copy User URL to profile, friend, member and voice user menus.")
    }
}
pub fn user_url(id: discord::model::Id) -> String {
    format!("<https://discord.com/users/{}>", id.0)
}

pub const CHARACTER_COUNTER_ID: &str = "CharacterCounter";
pub const REPLY_TIMESTAMP_ID: &str = "ReplyTimestamp";
pub const NO_TYPING_ANIMATION_ID: &str = "NoTypingAnimation";

/// Native port of the visible chat/forum character counter.
pub struct CharacterCounter;
impl Plugin for CharacterCounter {
    fn meta(&self) -> PluginMeta {
        meta(CHARACTER_COUNTER_ID, "Counts draft characters in chat and forum posts; optionally highlights the count near the limit.")
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::bool("colorEffects", "Color effects", "Highlight the count near the character limit.", true)]
    }
}
/// JavaScript counts UTF-16 code units, not Unicode scalar values.
pub fn character_count(text: &str) -> usize {
    text.encode_utf16().count()
}
pub fn chat_character_limit(premium_type: Option<u8>) -> usize {
    if premium_type == Some(2) { 4000 } else { 2000 }
}
/// Native color categories: neutral, caution, warning, danger.
pub fn counter_level(count: usize, limit: usize, color_effects: bool) -> u8 {
    if !color_effects || limit == 0 { return 0; }
    let percentage = count.saturating_mul(100) / limit;
    match percentage { 0..=49 => 0, 50..=74 => 1, 75..=89 => 2, _ => 3 }
}

pub struct ReplyTimestamp;
impl Plugin for ReplyTimestamp {
    fn meta(&self) -> PluginMeta {
        meta(REPLY_TIMESTAMP_ID, "Shows the original message time on loaded reply previews.")
    }
}
/// The comparison is against the reply's day, not today's date.
pub fn reply_timestamp(original: &str, reply: &str, time_format: &str) -> Option<String> {
    let original = chrono::DateTime::parse_from_rfc3339(original).ok()?.with_timezone(&chrono::Local);
    let reply = chrono::DateTime::parse_from_rfc3339(reply).ok()?.with_timezone(&chrono::Local);
    let time = original.format(time_format);
    Some(if original.date_naive() == reply.date_naive() {
        format!("[{time}]")
    } else {
        format!("[{}, {time}]", original.format("%d/%m/%Y"))
    })
}

pub struct NoTypingAnimation;
impl Plugin for NoTypingAnimation {
    fn meta(&self) -> PluginMeta {
        meta(NO_TYPING_ANIMATION_ID, "Stops the bouncing typing indicator dots while keeping the indicator visible.")
    }
}
pub fn animate_typing_dots(motion_allowed: bool, plugin_enabled: bool) -> bool {
    motion_allowed && !plugin_enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_url_matches_discord_markup() {
        assert_eq!(user_url(discord::model::Id(u64::MAX)), "<https://discord.com/users/18446744073709551615>");
    }
    #[test]
    fn character_counter_counts_utf16() {
        assert_eq!(character_count("a😀"), 3);
        assert_eq!(character_count("مرحبا"), 5);
        assert_eq!(chat_character_limit(Some(2)), 4000);
        assert_eq!(chat_character_limit(Some(1)), 2000);
        assert_eq!(chat_character_limit(None), 2000);
    }
    #[test]
    fn counter_thresholds() {
        for (n, level) in [(0,0),(999,0),(1000,1),(1499,1),(1500,2),(1799,2),(1800,3),(2500,3)] {
            assert_eq!(counter_level(n,2000,true),level);
        }
        assert_eq!(counter_level(2000,2000,false),0);
    }
    #[test]
    fn timestamps_compare_reply_day_and_reject_invalid_dates() {
        let date="2025-05-01T12:00:00Z";
        let same=reply_timestamp(date,date,"%H:%M").unwrap();
        assert_eq!(same.len(),7);
        let different=reply_timestamp(date,"2025-05-04T12:00:00Z","%H:%M").unwrap();
        assert!(different.contains('/'));
        assert!(reply_timestamp("bad",date,"%H:%M").is_none());
    }
    #[test]
    fn no_typing_animation_does_not_override_reduced_motion() {
        assert!(animate_typing_dots(true,false));
        assert!(!animate_typing_dots(true,true));
        assert!(!animate_typing_dots(false,false));
        assert!(!animate_typing_dots(false,true));
    }

    #[test]
    fn show_me_your_name_picks_the_names_like_vencord() {
        assert_eq!(shown_names("user-nick", "Boss", "deadlyskull"), ("deadlyskull".into(), Some("Boss".into())));
        assert_eq!(shown_names("nick-user", "Boss", "deadlyskull"), ("Boss".into(), Some("deadlyskull".into())));
        assert_eq!(shown_names("user", "Boss", "deadlyskull"), ("deadlyskull".into(), None));
        assert_eq!(shown_names("user-nick", "Deadlyskull", "deadlyskull"), ("Deadlyskull".into(), None), "the same name shows once");
    }

    #[test]
    fn the_call_timer_reads_as_a_stopwatch_or_in_words() {
        assert_eq!(call_time(65, false), "1:05");
        assert_eq!(call_time(3723, false), "1:02:03");
        assert_eq!(call_time(42, true), "42s");
        assert_eq!(call_time(3723, true), "1h 2m 3s");
    }
}
