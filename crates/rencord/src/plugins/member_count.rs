//! Port of Vencord's MemberCount: shows online and total member counts in
//! server list tooltips and at the top of the member list.

use crate::services::{CountSurface, UiContribution, UiRequest};
use crate::{Plugin, PluginMeta, SettingDef};

pub struct MemberCount;

impl Plugin for MemberCount {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::UI_POLICY
    }

    fn ui_policy(&self, cx: &crate::Cx, request: UiRequest) -> Option<UiContribution> {
        match request {
            UiRequest::MemberCount(surface) => {
                let key = match surface {
                    CountSurface::MemberList => "memberList",
                    CountSurface::GuildTooltip => "toolTip",
                };
                cx.settings.bool(key).then_some(UiContribution::Show)
            }
            _ => None,
        }
    }

    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "MemberCount",
            name: "MemberCount",
            description: "Shows how many members a server has, and how many are online, in its tooltip in the server list.",
            authors: &["RustCord", "p4han"],
            vencord_equivalent: Some("MemberCount"),
            default_enabled: false,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool(
                "toolTip",
                "Show in server tooltip",
                "Show online and total member counts in the server list tooltip.",
                true,
            ),
            SettingDef::bool(
                "memberList",
                "Show in member list",
                "Show online and total member counts at the top of the member list.",
                true,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginSettings;

    #[test]
    fn defaults_match_spec() {
        let meta = MemberCount.meta();
        assert_eq!(meta.id, "MemberCount");
        assert!(!meta.default_enabled);
        let settings = PluginSettings::new(MemberCount.settings(), Default::default());
        assert!(settings.bool("toolTip"));
        assert!(settings.bool("memberList"));
    }
}
