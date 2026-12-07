//! BetterNsfwTag: an NSFW badge after the name of age-restricted channels
//! in the channel list.

use crate::services::{UiContribution, UiRequest};
use crate::{Plugin, PluginMeta};

pub struct BetterNsfwTag;

impl Plugin for BetterNsfwTag {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::UI_POLICY
    }

    fn ui_policy(&self, _cx: &crate::Cx, request: UiRequest) -> Option<UiContribution> {
        matches!(request, UiRequest::AgeRestrictedBadge { nsfw: true })
            .then_some(UiContribution::Show)
    }

    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "BetterNsfwTag",
            name: "BetterNsfwTag",
            description:
                "Adds a clear NSFW badge next to age-restricted channels in the channel list.",
            authors: &["RustCord", "p4han"],
            vencord_equivalent: None,
            default_enabled: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_matches_spec() {
        let meta = BetterNsfwTag.meta();
        assert_eq!(meta.id, "BetterNsfwTag");
        assert!(!meta.default_enabled);
    }
}
