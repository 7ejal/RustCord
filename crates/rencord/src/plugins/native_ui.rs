//! Independently implemented native behavior using SDK UI/command contracts.
//! Upstream reference: Vencord pinned catalog, characterCounter and copyUserURLs.
use crate::services::{
    Capability, ComposerLabel, ComposerView, HostAction, Tone, UserCommand, UserTarget,
};
use crate::{Cx, Plugin, PluginMeta, SettingDef};

fn meta(id: &'static str, description: &'static str) -> PluginMeta {
    PluginMeta {
        id,
        name: id,
        description,
        authors: &["RustCord contributors"],
        vencord_equivalent: Some(id),
        default_enabled: false,
    }
}

pub struct CharacterCounter;
impl Plugin for CharacterCounter {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::COMPOSER
    }

    fn meta(&self) -> PluginMeta {
        meta(
            "CharacterCounter",
            "Displays the draft and selected character count against the account message limit.",
        )
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::bool(
            "colorEffects",
            "Color effects",
            "Warn as the draft approaches the character limit.",
            true,
        )]
    }
    fn composer_label(&self, cx: &Cx, view: ComposerView<'_>) -> Option<ComposerLabel> {
        if view.text.is_empty() || view.limit == 0 {
            return None;
        }
        let count = view.text.encode_utf16().count();
        let selected = view.selected.map(|s| s.encode_utf16().count()).unwrap_or(0);
        let tone = if !cx.settings.bool("colorEffects") {
            Tone::Normal
        } else if count.saturating_mul(100) >= view.limit.saturating_mul(90) {
            Tone::Danger
        } else if count.saturating_mul(100) >= view.limit.saturating_mul(75) {
            Tone::Warning
        } else if count.saturating_mul(100) >= view.limit.saturating_mul(50) {
            Tone::Caution
        } else {
            Tone::Muted
        };
        let text = if selected == 0 {
            format!("{count}/{}", view.limit)
        } else {
            format!("{selected}/{count}/{}", view.limit)
        };
        Some(ComposerLabel { text, tone })
    }
}

pub struct CopyUserUrls;
impl Plugin for CopyUserUrls {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::NONE
    }

    fn meta(&self) -> PluginMeta {
        meta(
            "CopyUserURLs",
            "Adds a Copy User URL action to supported native user menus.",
        )
    }
    fn capabilities(&self) -> &'static [Capability] {
        &[Capability::ClipboardWrite]
    }
    fn user_commands(&self) -> &'static [UserCommand] {
        &[UserCommand {
            id: "copy-user-url",
            label: "Copy User URL",
            capability: Capability::ClipboardWrite,
        }]
    }
    fn run_user_command(
        &mut self,
        _: &Cx,
        command: &str,
        target: UserTarget,
    ) -> Option<HostAction> {
        (command == "copy-user-url" && target.user.0 != 0)
            .then(|| HostAction::CopyText(format!("<https://discord.com/users/{}>", target.user)))
    }
}

/// Native rounding policy, independently implemented against the pinned
/// upstream behavior (floor while enabled, default rounding when disabled).
pub struct DontRoundMyTimestamps;
impl Plugin for DontRoundMyTimestamps {
    fn hook_mask(&self) -> crate::hooks::HookMask {
        crate::hooks::HookMask::UI_POLICY
    }
    fn meta(&self) -> PluginMeta {
        meta(
            "DontRoundMyTimestamps",
            "Rounds relative timestamps down instead of to the nearest unit.",
        )
    }
    fn ui_policy(
        &self,
        _: &Cx,
        request: crate::services::UiRequest,
    ) -> Option<crate::services::UiContribution> {
        matches!(request, crate::services::UiRequest::RelativeTimeRounding)
            .then_some(crate::services::UiContribution::FloorRelativeTime)
    }
}
