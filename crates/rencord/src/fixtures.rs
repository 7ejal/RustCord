//! Synthetic, opt-in SDK exercise. Never part of the production registry.
use crate::{
    commands::{MenuCommand, MenuTarget},
    descriptor::Descriptor,
    events::{ServiceContext, StoreView},
    local_commands::{Arguments, LocalCommand, LocalResult},
    notices::NoticeSpec,
    services::{Capability, HostAction, Tone},
    surfaces::{Surface, SurfaceItem, WidgetValue},
    Cx, HookMask, Plugin, PluginMeta,
};
use std::time::Duration;

#[derive(Default)]
pub struct NativeSdkFixture {
    checked: bool,
    value: String,
}
impl Plugin for NativeSdkFixture {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: "NativeSdkFixture",
            name: "Native SDK fixture",
            description: "Synthetic demo-only SDK integration exercise",
            authors: &["RustCord"],
            vencord_equivalent: None,
            default_enabled: false,
        }
    }
    fn descriptor(&self) -> Descriptor {
        Descriptor {
            category: "Development",
            ..Descriptor::default()
        }
    }
    fn hook_mask(&self) -> HookMask {
        HookMask::SURFACE
    }
    fn capabilities(&self) -> &'static [Capability] {
        &[
            Capability::LocalNotification,
            Capability::LocalPreferenceWrite,
            Capability::UserFileImport,
            Capability::UserFileExport,
            Capability::Navigate,
            Capability::LocalDialog,
            Capability::WindowAttention,
            Capability::DesktopNotification,
        ]
    }
    fn local_commands(&self) -> &'static [LocalCommand] {
        &[LocalCommand {
            path: "probe",
            description: "Exercise scoped native notices",
            args: &[],
            capability: Some(Capability::LocalNotification),
        }]
    }
    fn run_local_command(
        &mut self,
        cx: &ServiceContext<'_>,
        path: &str,
        _: &Arguments,
    ) -> LocalResult {
        log::info!("SDK fixture local command: {path}");
        if path != "probe" {
            return LocalResult::Noop;
        }
        match cx.show_notice(NoticeSpec {
            key: "fixture".into(),
            text: "Native SDK fixture passed local command dispatch".into(),
            tone: Tone::Normal,
            lifetime: Duration::from_secs(15),
        }) {
            Ok(()) => LocalResult::Text("SDK fixture command executed".into()),
            Err(e) => LocalResult::Text(e.into()),
        }
    }
    fn menu_commands(&self, _: &Cx, target: MenuTarget) -> Vec<MenuCommand> {
        let mut commands = vec![MenuCommand {
            id: "notice",
            label: "SDK fixture notice",
            capability: Capability::LocalNotification,
        }];
        if matches!(target, MenuTarget::Global | MenuTarget::Channel(_)) {
            commands.extend([
                MenuCommand {
                    id: "preference",
                    label: "SDK fixture preference",
                    capability: Capability::LocalPreferenceWrite,
                },
                MenuCommand {
                    id: "import",
                    label: "SDK fixture import",
                    capability: Capability::UserFileImport,
                },
                MenuCommand {
                    id: "export",
                    label: "SDK fixture export",
                    capability: Capability::UserFileExport,
                },
                MenuCommand {
                    id: "dialog",
                    label: "SDK fixture text dialog",
                    capability: Capability::LocalDialog,
                },
                MenuCommand {
                    id: "attention",
                    label: "SDK fixture window attention",
                    capability: Capability::WindowAttention,
                },
                MenuCommand {
                    id: "os_notice",
                    label: "SDK fixture OS notification",
                    capability: Capability::DesktopNotification,
                },
            ]);
        }
        commands
    }
    fn run_menu_command_scoped(
        &mut self,
        cx: &ServiceContext<'_>,
        _: MenuTarget,
        id: &str,
    ) -> Option<HostAction> {
        log::info!("SDK fixture menu command: {id}");
        match id {
            "notice" => {
                let _ = cx.show_notice(NoticeSpec {
                    key: "fixture".into(),
                    text: "Native SDK fixture notice".into(),
                    tone: Tone::Normal,
                    lifetime: Duration::from_secs(15),
                });
                Some(HostAction::Notify("SDK fixture click executed".into()))
            }
            "preference" => Some(HostAction::RequestPreference(
                crate::services::PreferenceChange {
                    key: crate::services::LocalPreference::Hour24,
                    value: !cx.store?.client_preferences()?.hour24,
                },
            )),
            "dialog" => Some(HostAction::Desktop(crate::desktop::Request::Dialog {
                tag: "fixture-dialog".into(),
                dialog: crate::desktop::Dialog::Text {
                    message: "Enter synthetic fixture text".into(),
                    initial: "fixture".into(),
                    max_bytes: 64,
                },
            })),
            "os_notice" => Some(HostAction::Desktop(
                crate::desktop::Request::OsNotification {
                    tag: "fixture-os-notice",
                    text: "Synthetic native SDK notification".into(),
                },
            )),
            "attention" => Some(HostAction::Desktop(
                crate::desktop::Request::WindowAttention {
                    tag: "fixture-attention".into(),
                },
            )),
            "import" => Some(HostAction::Desktop(crate::desktop::Request::ImportText {
                tag: "fixture".into(),
            })),
            "export" => Some(HostAction::Desktop(crate::desktop::Request::ExportText {
                tag: "fixture".into(),
                text: "Synthetic SDK fixture output".into(),
            })),
            _ => None,
        }
    }
    fn surface_items(&self, _: &Cx, surface: Surface, _: &dyn StoreView) -> Vec<SurfaceItem> {
        match surface {
            Surface::ComposerToolbar { .. } => vec![SurfaceItem::Button {
                id: "notice_toolbar",
                command: "notice",
            }],
            Surface::ComposerFooter { .. } | Surface::SettingsPanel => vec![
                SurfaceItem::StyledLabel {
                    id: "fixture",
                    text: "SDK fixture active".into(),
                    style: crate::surfaces::LabelStyle {
                        tone: Tone::Normal,
                        size: crate::surfaces::LabelSize::Normal,
                        strong: true,
                        monospace: false,
                    },
                },
                SurfaceItem::Button {
                    id: "notice",
                    command: "notice",
                },
                SurfaceItem::Toggle {
                    id: "toggle",
                    label: "SDK fixture toggle".into(),
                    checked: self.checked,
                    command: "notice",
                },
                SurfaceItem::TextField {
                    id: "text",
                    label: "SDK fixture text".into(),
                    value: self.value.clone(),
                    max_bytes: 64,
                    command: "notice",
                },
                SurfaceItem::Button {
                    id: "preference",
                    command: "preference",
                },
            ],
            Surface::MessageHover { .. } | Surface::RailTop | Surface::RailBottom => {
                vec![SurfaceItem::Button {
                    id: "notice",
                    command: "notice",
                }]
            }
            Surface::MemberRow { .. }
            | Surface::GroupMemberRow { .. }
            | Surface::FriendRow { .. }
            | Surface::ProfileBadges { .. } => vec![SurfaceItem::Badge {
                id: "badge",
                text: "SDK".into(),
                tooltip: "Synthetic local badge".into(),
            }],
            _ => vec![SurfaceItem::Label {
                id: "fixture",
                text: "SDK surface".into(),
                tone: Tone::Muted,
            }],
        }
    }
    fn run_widget_input(
        &mut self,
        _: &ServiceContext<'_>,
        _: Surface,
        _: &str,
        value: &WidgetValue,
    ) -> LocalResult {
        log::info!(
            "SDK fixture widget interaction: {}",
            match value {
                WidgetValue::Toggle(_) => "toggle",
                WidgetValue::Text(_) => "text",
            }
        );
        match value {
            WidgetValue::Toggle(v) => {
                self.checked = *v;
                LocalResult::Text(format!("SDK fixture toggle: {v}"))
            }
            WidgetValue::Text(v) => {
                self.value = v.clone();
                LocalResult::Text("SDK fixture text accepted".into())
            }
        }
    }
    fn on_desktop_result(&mut self, cx: &ServiceContext<'_>, result: crate::desktop::Result) {
        let description = match result.value {
            crate::desktop::ResultValue::Text(_) => "SDK fixture dialog submitted",
            crate::desktop::ResultValue::Confirmed => "SDK fixture dialog confirmed",
            crate::desktop::ResultValue::AttentionRequested => "SDK fixture attention requested",

            crate::desktop::ResultValue::Imported(_) => "SDK fixture import complete",
            crate::desktop::ResultValue::Exported => "SDK fixture export complete",
            crate::desktop::ResultValue::Cancelled => "SDK fixture request cancelled",
            _ => "SDK fixture request finished",
        };
        let _ = cx.show_notice(NoticeSpec {
            key: "desktop".into(),
            text: description.into(),
            tone: Tone::Normal,
            lifetime: Duration::from_secs(10),
        });
    }
}
