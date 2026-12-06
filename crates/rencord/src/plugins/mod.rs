//! Built-in Rencord plugins. To add one: implement [`crate::Plugin`] in a new
//! module and register it in [`builtin`].

mod always_trust;
pub mod appearance;
mod anonymise_file_names;
mod better_nsfw_tag;
mod clear_urls;
mod game_activity_toggle;
mod member_count;
mod message_logger;
pub mod message_select;
mod no_blocked_messages;
mod no_reply_mention;
mod platform_indicators;
mod reverse_image_search;
mod send_timestamps;
mod silent_message_toggle;
mod silent_typing;
mod text_replace;
mod translate;
pub mod ui_plugins;
mod unindent;
mod javascript;

pub use always_trust::AlwaysTrust;
pub use anonymise_file_names::AnonymiseFileNames;
pub use better_nsfw_tag::BetterNsfwTag;
pub use clear_urls::ClearUrls;
pub use game_activity_toggle::GameActivityToggle;
pub use member_count::MemberCount;
pub use message_logger::MessageLogger;
pub use message_select::MessageSelect;
pub use no_blocked_messages::NoBlockedMessages;
pub use no_reply_mention::NoReplyMention;
pub use platform_indicators::PlatformIndicators;
pub use reverse_image_search::ReverseImageSearch;
pub use send_timestamps::SendTimestamps;
pub use silent_message_toggle::SilentMessageToggle;
pub use silent_typing::SilentTyping;
pub use text_replace::TextReplace;
pub use translate::Translate;
pub use ui_plugins::{CallTimer, ReadAllNotificationsButton, ShowMeYourName, TypingIndicator};
pub use unindent::Unindent;

use crate::Plugin;

pub fn builtin() -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(MessageLogger),
        Box::new(ClearUrls),
        Box::new(MessageSelect),
        Box::new(SilentTyping),
        Box::new(NoReplyMention),
        Box::new(TextReplace),
        Box::new(SendTimestamps),
        Box::new(MemberCount),
        Box::new(PlatformIndicators),
        Box::new(AnonymiseFileNames),
        Box::new(Unindent),
        Box::new(ReverseImageSearch),
        Box::new(Translate),
        Box::new(SilentMessageToggle),
        Box::new(ReadAllNotificationsButton),
        Box::new(ShowMeYourName),
        Box::new(TypingIndicator),
        Box::new(CallTimer),
        Box::new(ui_plugins::CharacterCounter),
        Box::new(ui_plugins::CopyUserURLs),
        Box::new(appearance::ForceOwnerCrown),
        Box::new(appearance::NoProfileThemes),
        Box::new(appearance::NoPendingCount),
        Box::new(appearance::ImageFilename),
        Box::new(appearance::MessageLatency),
        Box::new(appearance::DontRoundMyTimestamps),
        Box::new(ui_plugins::ReplyTimestamp),
        Box::new(ui_plugins::NoTypingAnimation),
        Box::new(AlwaysTrust),
        Box::new(NoBlockedMessages),
        Box::new(BetterNsfwTag),
        Box::new(GameActivityToggle),
        Box::new(javascript::JavaScriptPlugin::default()),
        Box::new(javascript::VencordModulePlugin::new(0)),
        Box::new(javascript::VencordModulePlugin::new(1)),
        Box::new(javascript::VencordModulePlugin::new(2)),
        Box::new(javascript::VencordModulePlugin::new(3)),
    ]
}

#[cfg(test)]
mod compatibility_tests {
    use super::*;
    #[test]
    fn all_native_catalog_mappings_are_unique_and_registered() {
        let entries = builtin();
        let catalog = crate::vencord_catalog::catalog();
        let names: std::collections::HashSet<_> = entries.iter().filter_map(|e|e.meta().vencord_equivalent).collect();
        let ledger: serde_json::Value = serde_json::from_str(include_str!("../../../../docs/native-plugin-ledger.json")).unwrap();
        let audited = ledger["plugins"].as_array().unwrap();
        let documented_ports: std::collections::HashSet<_> = audited.iter()
            .filter(|row| row["native"].is_object())
            .map(|row| row["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, documented_ports);
        assert!(names.iter().all(|name|catalog.iter().any(|row|row.name.as_str()==*name)));
        assert_eq!(entries.iter().filter(|e|e.meta().vencord_equivalent.is_some()).count(),names.len());
        for name in ["CharacterCounter","ReplyTimestamp","NoTypingAnimation","CopyUserURLs"] {
            assert!(entries.iter().any(|e|e.meta().id==name && !e.meta().default_enabled));
        }
    }
}
