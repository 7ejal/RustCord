//! Port of Vencord's NoBlockedMessages: hides messages from blocked (and
//! optionally ignored) users completely.

use crate::services::{UiContribution, UiRequest};
use crate::{Plugin, PluginMeta, SettingDef};

pub struct NoBlockedMessages;

impl Plugin for NoBlockedMessages {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::UI_POLICY
    }

    fn ui_policy(&self, cx: &crate::Cx, request: UiRequest) -> Option<UiContribution> {
        matches!(request, UiRequest::RelationshipFilter).then(|| {
            UiContribution::HideRelationships {
                blocked: true,
                ignored: cx.settings.bool("alsoHideIgnored"),
            }
        })
    }

    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "NoBlockedMessages",
            name: "NoBlockedMessages",
            description: "Hides messages from blocked (and optionally ignored) users completely.",
            authors: &["RustCord", "p4han"],
            vencord_equivalent: Some("NoBlockedMessages"),
            default_enabled: false,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::bool(
            "alsoHideIgnored",
            "Also hide ignored users",
            "Hide messages from users you have ignored as well as blocked users.",
            true,
        )]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginSettings;

    #[test]
    fn defaults_match_spec() {
        let meta = NoBlockedMessages.meta();
        assert_eq!(meta.id, "NoBlockedMessages");
        assert!(!meta.default_enabled);
        let settings = PluginSettings::new(NoBlockedMessages.settings(), Default::default());
        assert!(settings.bool("alsoHideIgnored"));
    }
}
