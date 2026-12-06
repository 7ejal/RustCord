//! Native presentation features. They operate on data the client already has;
//! no network calls, permissions changes, or additional Discord data are used.
use crate::{Plugin, PluginMeta, PluginSettings, SettingDef};
use discord::model::{Id, Message};

pub const OWNER_CROWN: &str = "ForceOwnerCrown";
pub const NO_PROFILE_THEMES: &str = "NoProfileThemes";
pub const NO_PENDING_COUNT: &str = "NoPendingCount";
pub const IMAGE_FILENAME: &str = "ImageFilename";
pub const MESSAGE_LATENCY: &str = "MessageLatency";
pub const DONT_ROUND_TIMESTAMPS: &str = "DontRoundMyTimestamps";

fn meta(id: &'static str, description: &'static str) -> PluginMeta {
    PluginMeta {
        id,
        name: id,
        description,
        authors: &["RustCord fork contributors"],
        vencord_equivalent: Some(id),
        default_enabled: false,
    }
}

pub struct DontRoundMyTimestamps;
impl Plugin for DontRoundMyTimestamps {
    fn meta(&self) -> PluginMeta {
        meta(DONT_ROUND_TIMESTAMPS, "Round down relative timestamps.")
    }
}

pub struct ForceOwnerCrown;
impl Plugin for ForceOwnerCrown {
    fn meta(&self) -> PluginMeta {
        meta(OWNER_CROWN, "Show the server owner's crown even when a hoisted administrator role normally hides it.")
    }
}
pub fn owner_crown(normal: Option<Id>, owner: Option<Id>, enabled: bool) -> Option<Id> {
    if enabled {
        owner
    } else {
        normal
    }
}

/// Discord's `<t:…:R>` wording (moment.js thresholds): "a few seconds ago",
/// "a minute ago", "5 minutes ago", "an hour ago", "a day ago", "in 3 days"…
pub fn relative_time(secs: i64, round_down: bool) -> String {
    let s = secs.unsigned_abs() as f64;
    let (m, h, d) = (s / 60.0, s / 3600.0, s / 86_400.0);
    let round = if round_down { f64::floor } else { f64::round };
    let text = if s < 45.0 {
        "a few seconds".to_string()
    } else if s < 90.0 || (round_down && m < 2.0) {
        "a minute".to_string()
    } else if m < 45.0 {
        format!("{} minutes", round(m) as i64)
    } else if m < 90.0 || (round_down && h < 2.0) {
        "an hour".to_string()
    } else if h < 22.0 {
        format!("{} hours", round(h) as i64)
    } else if h < 36.0 || (round_down && d < 2.0) {
        "a day".to_string()
    } else if d < 26.0 {
        format!("{} days", round(d) as i64)
    } else if d < 45.0 {
        "a month".to_string()
    } else if d < 320.0 {
        let months = if round_down {
            round(d / 30.4).max(1.0)
        } else {
            round(d / 30.4).max(2.0)
        };
        if months == 1.0 {
            "a month".to_string()
        } else {
            format!("{} months", months as i64)
        }
    } else if d < 548.0 {
        "a year".to_string()
    } else {
        let years = round(d / 365.0) as i64;
        if years == 1 {
            "a year".to_string()
        } else {
            format!("{years} years")
        }
    };
    if secs > 0 {
        format!("in {text}")
    } else {
        format!("{text} ago")
    }
}

#[test]
fn relative_timestamp_rounding_modes() {
    let day = 86_400;
    let older = -7 * 365 * day - 219 * day;
    assert_eq!(relative_time(older, false), "8 years ago");
    assert_eq!(relative_time(older, true), "7 years ago");
    assert_eq!(relative_time(110, false), "in 2 minutes");
    assert_eq!(relative_time(110, true), "in a minute");
    assert_eq!(relative_time(-50 * day, true), "a month ago");
    assert_eq!(relative_time(-600 * day, true), "a year ago");
}

#[test]
fn relative_timestamp_toggle_persists_and_can_be_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rencord.json");
    let mut manager = crate::Rencord::load(Some(path.clone()));
    let index = manager
        .entries()
        .iter()
        .position(|entry| entry.meta.id == DONT_ROUND_TIMESTAMPS)
        .unwrap();
    assert!(manager.enabled(DONT_ROUND_TIMESTAMPS).is_none());
    manager.set_enabled(index, true);
    let mut reloaded = crate::Rencord::load(Some(path.clone()));
    assert!(reloaded.enabled(DONT_ROUND_TIMESTAMPS).is_some());
    reloaded.set_enabled(index, false);
    assert!(crate::Rencord::load(Some(path))
        .enabled(DONT_ROUND_TIMESTAMPS)
        .is_none());
}

pub struct NoProfileThemes;
impl Plugin for NoProfileThemes {
    fn meta(&self) -> PluginMeta {
        meta(
            NO_PROFILE_THEMES,
            "Hide other users' profile theme colors without changing your own profile theme.",
        )
    }
}
pub fn profile_theme_allowed(global: bool, enabled: bool, user: Id, me: Option<Id>) -> bool {
    global && (!enabled || Some(user) == me)
}

pub struct NoPendingCount;
impl Plugin for NoPendingCount {
    fn meta(&self) -> PluginMeta {
        meta(NO_PENDING_COUNT, "Hide friend and message-request notification badges without hiding either request page. RustCord does not currently display premium-offer badges.")
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool(
                "hideFriendRequestsCount",
                "Hide friend request badges",
                "Hide numeric badges, not the pending requests.",
                true,
            ),
            SettingDef::bool(
                "hideMessageRequestsCount",
                "Hide message request badges",
                "Keep the requests page available.",
                true,
            ),
        ]
    }
}
pub fn request_badge(count: u32, settings: Option<&PluginSettings>, setting: &str) -> u32 {
    if settings.is_some_and(|s| s.bool(setting)) {
        0
    } else {
        count
    }
}

pub struct ImageFilename;
impl Plugin for ImageFilename {
    fn meta(&self) -> PluginMeta {
        meta(IMAGE_FILENAME, "Show the filename of images on hover, or the complete URL for GIF providers and when requested.")
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::bool(
            "showFullUrl",
            "Show full URL",
            "Display the original image URL instead of only the filename.",
            false,
        )]
    }
}
pub fn image_title(src: &str, full: bool) -> Option<String> {
    let url = url::Url::parse(src).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    let gif_provider = ["tenor.com", "giphy.com", "imgur.com"]
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")));
    let filename = url.path_segments()?.next_back()?;
    let image = filename.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif"
        )
    });
    if gif_provider || (image && full) {
        Some(src.to_owned())
    } else if image {
        Some(filename.to_owned())
    } else {
        None
    }
}

pub struct MessageLatency;
impl Plugin for MessageLatency {
    fn meta(&self) -> PluginMeta {
        meta(MESSAGE_LATENCY, "Compare a message's nonce with its server-assigned timestamp and display an indicator for unusually long sends or clock differences.")
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::number(
                "latency",
                "Threshold (seconds)",
                "Minimum delay to display.",
                2.0,
                0.0,
                120.0,
            ),
            SettingDef::bool(
                "detectDiscordKotlin",
                "Detect old Android client",
                "Recognize the known legacy timestamp offset.",
                true,
            ),
            SettingDef::bool(
                "showMillis",
                "Show milliseconds",
                "Use millisecond precision rather than rounded seconds.",
                false,
            ),
            SettingDef::bool(
                "ignoreSelf",
                "Ignore my messages",
                "Hide indicators on your own messages.",
                false,
            ),
        ]
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Latency {
    pub tooltip: String,
    /// 0 neutral, 1 caution, 2 severe, 3 suspected legacy Android.
    pub level: u8,
}
fn duration_text(ms: u64, show_ms: bool) -> String {
    let parts = [
        (86_400_000, "day"),
        (3_600_000, "hour"),
        (60_000, "minute"),
        (1000, "second"),
        (1, "millisecond"),
    ];
    let mut remain = ms;
    let mut out = Vec::new();
    for (unit, label) in parts {
        if unit == 1 && !show_ms {
            break;
        }
        let n = remain / unit;
        remain %= unit;
        if n > 0 {
            out.push(format!("{n} {label}{}", if n == 1 { "" } else { "s" }));
        }
    }
    if out.is_empty() {
        "0 seconds".into()
    } else {
        out.join(", ")
    }
}
pub fn message_latency(m: &Message, me: Option<Id>, settings: &PluginSettings) -> Option<Latency> {
    if m.author.bot
        || m.meta.pending
        || m.meta.failed
        || (settings.bool("ignoreSelf") && Some(m.author.id) == me)
    {
        return None;
    }
    let nonce = Id::from_value(m.nonce.as_ref()?)?;
    if nonce.0 == 0 || m.id.0 == 0 {
        return None;
    }
    let mut delta = m.id.timestamp_ms() as i64 - nonce.timestamp_ms() as i64;
    if !settings.bool("showMillis") {
        delta = (delta + 500).div_euclid(1000) * 1000;
    }
    const LEGACY_OFFSET: i64 = 1_471_228_928;
    let legacy = settings.bool("detectDiscordKotlin") && delta <= -(LEGACY_OFFSET - 86_400_000);
    if legacy {
        delta += LEGACY_OFFSET;
    }
    let absolute = delta.unsigned_abs();
    let threshold = (settings.number("latency").clamp(0.0, 120.0) * 1000.0) as u64;
    if absolute < threshold && !legacy {
        return None;
    }
    let desc = duration_text(absolute, settings.bool("showMillis"));
    let mut tooltip = if delta < 0 {
        format!("Sender's clock appears {desc} ahead.")
    } else {
        format!("Message send delay: {desc}.")
    };
    if legacy {
        tooltip.push_str(" A legacy Android client timestamp offset may be present.");
    }
    let level = if legacy {
        3
    } else if delta < 0 || absolute >= 120_000 {
        0
    } else if absolute >= threshold.saturating_mul(2) {
        2
    } else {
        1
    };
    Some(Latency { tooltip, level })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SettingValue;
    fn settings(plugin: &dyn Plugin) -> PluginSettings {
        PluginSettings::new(plugin.settings(), Default::default())
    }
    #[test]
    fn crown_uses_real_owner_and_never_invents_one() {
        assert_eq!(owner_crown(None, Some(Id(4)), true), Some(Id(4)));
        assert_eq!(owner_crown(None, Some(Id(4)), false), None);
        assert_eq!(owner_crown(Some(Id(4)), None, true), None);
    }
    #[test]
    fn hide_other_themes_preserves_own_and_global_preference() {
        assert!(profile_theme_allowed(true, true, Id(1), Some(Id(1))));
        assert!(!profile_theme_allowed(true, true, Id(2), Some(Id(1))));
        assert!(!profile_theme_allowed(false, true, Id(1), Some(Id(1))));
        assert!(profile_theme_allowed(true, false, Id(2), Some(Id(1))));
    }
    #[test]
    fn request_badges_are_independent() {
        let mut s = settings(&NoPendingCount);
        assert_eq!(request_badge(12, None, "hideFriendRequestsCount"), 12);
        assert_eq!(request_badge(12, Some(&s), "hideFriendRequestsCount"), 0);
        s.set("hideFriendRequestsCount", SettingValue::Bool(false));
        assert_eq!(request_badge(12, Some(&s), "hideFriendRequestsCount"), 12);
        assert_eq!(request_badge(8, Some(&s), "hideMessageRequestsCount"), 0);
    }
    #[test]
    fn image_title_uses_safe_url_parsing_and_real_host_boundaries() {
        assert_eq!(
            image_title("https://cdn.example.com/a%20b.PNG?x=1", false).as_deref(),
            Some("a%20b.PNG")
        );
        assert_eq!(
            image_title("https://media.tenor.com/abc", false).as_deref(),
            Some("https://media.tenor.com/abc")
        );
        assert_eq!(
            image_title("https://example.com/a.jpg", true).as_deref(),
            Some("https://example.com/a.jpg")
        );
        assert_eq!(
            image_title("https://tenor.com.example.com/noext", false),
            None
        );
        assert_eq!(image_title("file:///private/a.png", true), None);
        assert_eq!(image_title("not a url", true), None);
    }
    fn sample(delta: i64) -> Message {
        let now = 1_780_000_000_000u64;
        Message {
            id: Id::from_timestamp_ms(now),
            nonce: Some(serde_json::json!(Id::from_timestamp_ms(
                (now as i64 - delta) as u64
            )
            .0
            .to_string())),
            author: discord::model::User {
                id: Id(7),
                ..Default::default()
            },
            ..Default::default()
        }
    }
    #[test]
    fn message_latency_threshold_and_clock_skew() {
        let s = settings(&MessageLatency);
        assert!(message_latency(&sample(1000), None, &s).is_none());
        assert_eq!(message_latency(&sample(2000), None, &s).unwrap().level, 1);
        assert_eq!(message_latency(&sample(4000), None, &s).unwrap().level, 2);
        assert!(message_latency(&sample(-3000), None, &s)
            .unwrap()
            .tooltip
            .contains("ahead"));
        assert_eq!(
            message_latency(&sample(-1_471_228_928), None, &s)
                .unwrap()
                .level,
            3
        );
    }
    #[test]
    fn latency_skips_bots_and_invalid_nonces_and_respects_preferences() {
        let mut s = settings(&MessageLatency);
        let mut m = sample(2345);
        s.set("showMillis", SettingValue::Bool(true));
        assert!(message_latency(&m, None, &s)
            .unwrap()
            .tooltip
            .contains("345 milliseconds"));
        s.set("ignoreSelf", SettingValue::Bool(true));
        assert!(message_latency(&m, Some(Id(7)), &s).is_none());
        m.author.bot = true;
        assert!(message_latency(&m, None, &s).is_none());
        m.author.bot = false;
        m.nonce = Some(serde_json::json!("invalid"));
        assert!(message_latency(&m, None, &s).is_none());
    }
}
