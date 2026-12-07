//! # Rencord
//!
//! RustCord's built-in client-mod system: a native take on Vencord.
//!
//! Vencord plugins patch Discord's web bundle and React tree, which a native
//! client doesn't have. Rencord instead exposes typed hooks at the points
//! Vencord plugins usually patch (sending, editing, incoming messages,
//! deletions, typing and message context menus), so Vencord plugins can be
//! ported natively. Settings are declarative and rendered by the client.

pub mod backup;
pub mod commands;
pub mod dependencies;
pub mod descriptor;
pub mod desktop;
pub mod events;
pub mod fixtures;
pub mod hooks;
pub mod local_commands;
pub mod metrics;
use metrics::HookKind;
pub mod message_hooks;
pub mod notices;
pub mod plugins;
pub mod presentation;
pub mod query;
pub mod relative_time;
pub mod services;
pub mod settings;
pub mod surfaces;
pub mod tasks;
pub mod theme;
mod timers;
pub mod views;

pub use settings::{
    PluginSettings, SettingDef, SettingError, SettingKind, SettingScope, SettingValue,
};

use commands::{CommandToken, MenuCommand, MenuTarget};
use dependencies::{DependencyError, Requirements};
use descriptor::{Descriptor, RuntimeState, SettingsChange, SettingsValues};
use discord::model::{Id, Message, OutgoingMessage};
use events::{
    CallbackPhase, ConnectionState, Event, EventContext, EventMask, ServiceContext, StoreView,
};
use hooks::HookMask;
use serde::{Deserialize, Serialize};
use services::{
    Capability, ComposerLabel, ComposerView, HostAction, UiContribution, UiRequest, UserCommand,
    UserTarget,
};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use surfaces::{RenderedItem, Surface, SurfaceItem};
use tasks::{Scope, TaskPool, TaskResult};
use timers::TimerPool;

#[derive(Clone, Debug)]
pub struct PluginMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub authors: &'static [&'static str],
    /// The Vencord plugin this recreates, if any.
    pub vencord_equivalent: Option<&'static str>,
    pub default_enabled: bool,
}

/// Context handed to every hook.
pub struct Cx<'a> {
    /// The logged-in user's id.
    pub me: Option<Id>,
    pub settings: &'a PluginSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteAction {
    /// Drop the message from the client (default Discord behaviour).
    Remove,
    /// Keep the message; the plugin has marked it in `msg.meta`.
    Keep,
}

#[derive(Clone, Debug)]
pub struct MessageAction {
    pub id: &'static str,
    pub label: String,
    pub danger: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionOutcome {
    Nothing,
    RemoveMessage,
    /// Open this address in the browser (the client opens https ones only).
    OpenUrl(String),
    Denied(String),
}

/// A Rencord plugin. Every hook has a no-op default, so a plugin only
/// implements what it needs.
pub trait Plugin: Send {
    fn meta(&self) -> PluginMeta;
    fn descriptor(&self) -> Descriptor {
        Descriptor::default()
    }
    /// Pure migration on a staged settings map. Legacy schema version is zero.
    fn migrate_settings(
        &self,
        from: u32,
        to: u32,
        _values: &mut SettingsValues,
    ) -> Result<(), String> {
        if from == to {
            Ok(())
        } else {
            Err("No settings migration supplied".into())
        }
    }
    /// Pure per-account storage migration. It receives only one staged namespace.
    fn migrate_storage(
        &self,
        from: u32,
        to: u32,
        _values: &mut events::StorageValues,
    ) -> Result<(), String> {
        if from == to {
            Ok(())
        } else {
            Err("No storage migration supplied".into())
        }
    }
    fn on_settings_changed(&mut self, _cx: &Cx, _revision: u64, _changes: &[SettingsChange]) {}
    /// Called after durable enablement and successful legacy start.
    fn on_desktop_result(&mut self, _cx: &ServiceContext<'_>, _result: desktop::Result) {}
    fn on_started(&mut self, _cx: &ServiceContext<'_>) {}
    fn on_settings_changed_scoped(
        &mut self,
        cx: &ServiceContext<'_>,
        revision: u64,
        changes: &[SettingsChange],
    ) {
        self.on_settings_changed(
            &Cx {
                me: cx.me,
                settings: cx.plugin,
            },
            revision,
            changes,
        );
    }
    fn on_task_result_scoped(&mut self, cx: &ServiceContext<'_>, result: TaskResult) {
        self.on_task_result(
            &Cx {
                me: cx.me,
                settings: cx.plugin,
            },
            result,
        );
    }
    fn on_timer_scoped(&mut self, cx: &ServiceContext<'_>, tag: &str) {
        self.on_timer(
            &Cx {
                me: cx.me,
                settings: cx.plugin,
            },
            tag,
        );
    }
    fn run_user_command_scoped(
        &mut self,
        cx: &ServiceContext<'_>,
        command: &str,
        target: UserTarget,
    ) -> Option<HostAction> {
        self.run_user_command(
            &Cx {
                me: cx.me,
                settings: cx.plugin,
            },
            command,
            target,
        )
    }
    fn run_menu_command_scoped(
        &mut self,
        cx: &ServiceContext<'_>,
        target: MenuTarget,
        command: &str,
    ) -> Option<HostAction> {
        self.run_menu_command(
            &Cx {
                me: cx.me,
                settings: cx.plugin,
            },
            target,
            command,
        )
    }

    fn settings(&self) -> Vec<SettingDef> {
        Vec::new()
    }

    /// Required dependencies and incompatible built-ins, using stable IDs.
    fn hook_mask(&self) -> HookMask {
        HookMask::ALL
    }
    fn requirements(&self) -> Requirements {
        Requirements::default()
    }
    /// Explicit subscription interests. Disabled plugins receive no events.
    fn event_mask(&self) -> EventMask {
        EventMask::NONE
    }
    fn on_event(&mut self, _cx: &EventContext<'_>, _event: Event) {}
    fn on_task_result(&mut self, _cx: &Cx, _result: TaskResult) {}
    fn on_timer(&mut self, _cx: &Cx, _tag: &str) {}

    /// Optional native message header name contribution. First provider wins.
    fn message_header_names(
        &self,
        _cx: &Cx,
        _nick: &str,
        _username: &str,
    ) -> Option<(String, Option<String>)> {
        None
    }

    fn capabilities(&self) -> &'static [Capability] {
        &[]
    }
    fn shortcuts(&self) -> &'static [local_commands::ShortcutSpec] {
        &[]
    }
    fn local_commands(&self) -> &'static [local_commands::LocalCommand] {
        &[]
    }
    fn run_local_command(
        &mut self,
        _cx: &ServiceContext<'_>,
        _path: &str,
        _args: &local_commands::Arguments,
    ) -> local_commands::LocalResult {
        local_commands::LocalResult::Noop
    }
    fn user_commands(&self) -> &'static [UserCommand] {
        &[]
    }
    fn run_user_command(
        &mut self,
        _cx: &Cx,
        _command: &str,
        _target: UserTarget,
    ) -> Option<HostAction> {
        None
    }
    fn run_widget_input(
        &mut self,
        _cx: &ServiceContext<'_>,
        _surface: Surface,
        _command: &str,
        _value: &surfaces::WidgetValue,
    ) -> local_commands::LocalResult {
        local_commands::LocalResult::Noop
    }
    fn surface_items(
        &self,
        _cx: &Cx,
        _surface: Surface,
        _store: &dyn StoreView,
    ) -> Vec<SurfaceItem> {
        Vec::new()
    }
    fn menu_group(&self, _cx: &Cx, _target: MenuTarget, _id: &str) -> commands::MenuGroup {
        commands::MenuGroup::General
    }
    fn menu_commands(&self, _cx: &Cx, _target: MenuTarget) -> Vec<MenuCommand> {
        Vec::new()
    }
    fn run_menu_command(
        &mut self,
        _cx: &Cx,
        _target: MenuTarget,
        _command: &str,
    ) -> Option<HostAction> {
        None
    }
    fn image_tooltip(&self, _cx: &Cx, _url: &str) -> Option<String> {
        None
    }
    fn composer_label(&self, _cx: &Cx, _view: ComposerView<'_>) -> Option<ComposerLabel> {
        None
    }
    fn ui_policy(&self, _cx: &Cx, _request: UiRequest) -> Option<UiContribution> {
        None
    }

    fn start(&mut self, _cx: &Cx) {}
    fn stop(&mut self, _cx: &Cx) {}
    fn try_start(&mut self, cx: &Cx) -> Result<(), String> {
        self.start(cx);
        Ok(())
    }
    fn try_stop(&mut self, cx: &Cx) -> Result<(), String> {
        self.stop(cx);
        Ok(())
    }

    fn before_send_draft(
        &mut self,
        _cx: &Cx,
        _context: message_hooks::SendContext,
        _draft: &mut message_hooks::SendDraft,
    ) -> bool {
        true
    }
    fn before_edit_draft(
        &mut self,
        _cx: &Cx,
        _context: message_hooks::EditContext,
        _content: &mut String,
    ) -> bool {
        true
    }

    /// Called before a message is sent. Mutate it, or return `false` to cancel.
    fn before_send(&mut self, _cx: &Cx, _msg: &mut OutgoingMessage) -> bool {
        true
    }

    /// Called before an edit is submitted. Return `false` to cancel.
    fn before_edit(&mut self, _cx: &Cx, _channel: Id, _content: &mut String) -> bool {
        true
    }

    /// A message arrived over the gateway.
    fn message_create(&mut self, _cx: &Cx, _msg: &mut Message) {}

    /// A message was edited. `new` starts as a copy of `old` with the update applied.
    fn message_update(&mut self, _cx: &Cx, _old: &Message, _new: &mut Message) {}

    /// A message was deleted.
    fn message_delete(&mut self, _cx: &Cx, _msg: &mut Message) -> DeleteAction {
        DeleteAction::Remove
    }

    /// RustCord is about to send a typing indicator. Return `false` to suppress it.
    fn typing(&mut self, _cx: &Cx, _channel: Id) -> bool {
        true
    }

    /// A reply to `author`'s message in `channel` is being started. Return
    /// `false` to start it with the reply bar's "@" (ping the author) off;
    /// the bar's toggle still has the last word.
    fn reply_mention(&mut self, _cx: &Cx, _channel: Id, _author: Id) -> bool {
        true
    }

    /// Extra entries for a message's context menu.
    fn message_actions(&self, _cx: &Cx, _msg: &Message) -> Vec<MessageAction> {
        Vec::new()
    }

    fn run_message_action(&mut self, _cx: &Cx, _action: &str, _msg: &mut Message) -> ActionOutcome {
        ActionOutcome::Nothing
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HookStats {
    pub calls: u64,
    pub panics: u64,
    pub total_nanos: u64,
    pub max_nanos: u64,
}

pub struct Entry {
    pub plugin: Box<dyn Plugin>,
    pub meta: PluginMeta,
    pub enabled: bool,
    pub desired_enabled: bool,
    pub descriptor: Descriptor,
    pub requirements: Requirements,
    pub capabilities: &'static [Capability],
    user_commands: &'static [UserCommand],
    local_commands: &'static [local_commands::LocalCommand],
    shortcuts: &'static [local_commands::ShortcutSpec],
    hook_mask: HookMask,
    event_mask: EventMask,
    pub state: RuntimeState,
    pub settings_revision: u64,
    pub restart_pending: bool,
    pub settings: PluginSettings,
    runtime_settings: PluginSettings,
    config_extra: BTreeMap<String, serde_json::Value>,
    grants: BTreeSet<Capability>,
    generation: u64,
    pub stats: HookStats,
    metrics: metrics::Metrics,
    pub last_service_error: Option<&'static str>,
    read_fault: AtomicBool,
    /// Set if the plugin panicked; it is disabled until restart.
    pub crashed: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PluginConfig {
    pub enabled: bool,
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub storage_schema_version: u32,
    #[serde(default)]
    pub settings: BTreeMap<String, SettingValue>,
    #[serde(default)]
    pub account_settings: BTreeMap<String, BTreeMap<String, SettingValue>>,
    #[serde(default)]
    pub grants: BTreeSet<Capability>,
    #[serde(default)]
    pub account_data: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ThemeConfig {
    /// URL or local file path of the active theme.
    #[serde(default)]
    pub source: Option<String>,
    /// QuickCSS, translated after the theme so it wins.
    #[serde(default)]
    pub quick_css: String,
    /// Base appearance: "dark" (default), "ash" or "onyx".
    #[serde(default)]
    pub base: String,
}

#[derive(Default, Serialize, Deserialize)]
struct ConfigFile {
    #[serde(default)]
    plugins: BTreeMap<String, PluginConfig>,
    #[serde(default)]
    theme: ThemeConfig,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

pub struct Rencord {
    entries: Vec<Entry>,
    by_id: BTreeMap<&'static str, usize>,
    unknown_plugins: BTreeMap<String, PluginConfig>,
    account_data: BTreeMap<String, BTreeMap<String, BTreeMap<String, serde_json::Value>>>,
    config_read_error: Option<String>,
    registration_errors: Vec<String>,
    // Only a synchronous bulk startup transaction may defer persistence.
    bulk_tasks: Option<Vec<(Scope, tasks::TaskRequest)>>,
    config_extra: BTreeMap<String, serde_json::Value>,
    path: Option<PathBuf>,
    me: Option<Id>,
    connection: ConnectionState,
    account_generation: u64,
    event_sequence: u64,
    last_selection: Option<(Option<Id>, Option<Id>)>,
    tasks: TaskPool,
    task_rejections: Vec<(Scope, TaskResult)>,
    timers: TimerPool,
    presentation: presentation::Presentation,
    notices: notices::Notices,
    pub theme: ThemeConfig,
}

impl Entry {
    fn activate(&mut self, me: Option<Id>) -> Result<(), String> {
        self.generation = self.generation.wrapping_add(1);
        self.read_fault.store(false, Ordering::Relaxed);
        self.enabled = true;
        self.state = RuntimeState::Starting;
        self.runtime_settings = self.settings.clone();
        self.crashed = None;
        let started = self.guarded(HookKind::Start, me, None, |p, cx| Some(p.try_start(cx)));
        match started {
            Some(Ok(())) if self.enabled => {
                self.state = RuntimeState::Running;
                self.restart_pending = false;
                Ok(())
            }
            Some(Err(error)) if self.enabled => {
                let cleanup = self.deactivate(me);
                if cleanup.is_ok() {
                    self.state = RuntimeState::Failed;
                }
                self.crashed = Some(format!("Plugin startup failed: {error}"));
                Err(self.crashed.clone().unwrap())
            }
            _ => Err(self
                .crashed
                .clone()
                .unwrap_or_else(|| "Plugin failed to start".into())),
        }
    }

    /// Fixed-size timing snapshots, including read-only native paint hooks.
    pub fn hook_metrics(&self) -> Vec<(HookKind, HookStats)> {
        self.metrics.snapshot()
    }

    fn active(&self) -> bool {
        self.enabled && !self.read_fault.load(Ordering::Relaxed)
    }

    fn read<R>(
        &self,
        kind: HookKind,
        me: Option<Id>,
        fallback: R,
        f: impl FnOnce(&dyn Plugin, &Cx) -> R,
    ) -> R {
        let cx = Cx {
            me,
            settings: &self.runtime_settings,
        };
        let started = Instant::now();
        let result = catch_unwind(AssertUnwindSafe(|| f(self.plugin.as_ref(), &cx)));
        self.metrics.record(
            kind,
            started.elapsed().as_nanos().min(u64::MAX as u128) as u64,
            result.is_err(),
        );
        match result {
            Ok(value) => value,
            Err(_) => {
                self.read_fault.store(true, Ordering::Relaxed);
                fallback
            }
        }
    }

    fn deactivate(&mut self, me: Option<Id>) -> Result<(), String> {
        self.generation = self.generation.wrapping_add(1);
        self.enabled = false;
        self.state = RuntimeState::Stopping;
        let cx = Cx {
            me,
            settings: &self.runtime_settings,
        };
        let started = Instant::now();
        let result = catch_unwind(AssertUnwindSafe(|| self.plugin.try_stop(&cx)));
        self.metrics.record(
            HookKind::Stop,
            started.elapsed().as_nanos().min(u64::MAX as u128) as u64,
            result.is_err(),
        );
        match result {
            Ok(Ok(())) => {
                self.state = RuntimeState::Disabled;
                Ok(())
            }
            Ok(Err(error)) => {
                self.state = RuntimeState::Failed;
                self.crashed = Some(format!("Plugin cleanup failed: {error}"));
                Err(self.crashed.clone().unwrap())
            }
            Err(_) => {
                log::error!("Rencord plugin {} panicked during cleanup", self.meta.id);
                self.state = RuntimeState::Quarantined;
                self.crashed = Some("This plugin crashed during cleanup.".into());
                Err(self.crashed.clone().unwrap())
            }
        }
    }

    /// Quarantine a panicking plugin and attempt best-effort cleanup once.
    /// Compiled-in Rust plugins are trusted code; panics are not a sandbox.
    fn guarded<R>(
        &mut self,
        kind: HookKind,
        me: Option<Id>,
        fallback: R,
        f: impl FnOnce(&mut dyn Plugin, &Cx) -> R,
    ) -> R {
        let cx = Cx {
            me,
            settings: &self.runtime_settings,
        };
        let started = Instant::now();
        let result = catch_unwind(AssertUnwindSafe(|| f(self.plugin.as_mut(), &cx)));
        let elapsed = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
        self.metrics.record(kind, elapsed, result.is_err());
        self.stats.calls = self.stats.calls.saturating_add(1);
        self.stats.total_nanos = self.stats.total_nanos.saturating_add(elapsed);
        self.stats.max_nanos = self.stats.max_nanos.max(elapsed);
        match result {
            Ok(r) => r,
            Err(_) => {
                self.stats.panics = self.stats.panics.saturating_add(1);
                log::error!("Rencord plugin {} panicked and was disabled", self.meta.id);
                let cleanup = self.deactivate(me);
                self.state = RuntimeState::Quarantined;
                self.crashed = Some(if cleanup.is_ok() {
                    "This plugin crashed and was disabled.".into()
                } else {
                    "This plugin crashed and cleanup also failed.".into()
                });
                fallback
            }
        }
    }
}

impl Rencord {
    /// Load built-in plugins and saved settings from `path` (if any).
    pub fn load(path: Option<PathBuf>) -> Self {
        Self::load_with(path, plugins::builtin())
    }

    /// Compose a reviewed, statically linked registry. Not a binary/source loader.
    pub fn load_with(path: Option<PathBuf>, plugins: Vec<Box<dyn Plugin>>) -> Self {
        let (mut file, config_read_error) = match path.as_deref() {
            Some(path) => match std::fs::read_to_string(path) {
                Ok(text) => match serde_json::from_str::<ConfigFile>(&text) {
                    Ok(file) => (file, None),
                    Err(_) => (ConfigFile::default(), Some("Invalid Rencord config. Original file preserved; writes disabled for this session.".into())),
                },
                Err(error) if error.kind() == io::ErrorKind::NotFound => (ConfigFile::default(), None),
                Err(_) => (ConfigFile::default(), Some("Could not read Rencord config. Writes disabled for this session.".into())),
            },
            None => (ConfigFile::default(), None),
        };
        let mut entries = Vec::new();
        let mut by_id = BTreeMap::new();
        let mut account_data = BTreeMap::new();
        let mut registration_errors = Vec::new();
        let mut migrated = false;
        for plugin in plugins {
            let metadata = catch_unwind(AssertUnwindSafe(|| {
                (
                    plugin.meta(),
                    plugin.descriptor(),
                    plugin.settings(),
                    plugin.requirements(),
                    plugin.capabilities(),
                    plugin.hook_mask(),
                    plugin.event_mask(),
                    plugin.user_commands(),
                    plugin.local_commands(),
                    plugin.shortcuts(),
                )
            }));
            let Ok((
                meta,
                descriptor,
                defs,
                requirements,
                capabilities,
                hook_mask,
                event_mask,
                user_commands,
                local_commands,
                shortcuts,
            )) = metadata
            else {
                registration_errors.push("Plugin metadata panicked".into());
                continue;
            };
            if by_id.contains_key(meta.id) {
                registration_errors.push(format!("Duplicate plugin ID: {}", meta.id));
                continue;
            }
            if let Err(error) = descriptor::validate(&meta, descriptor, &defs) {
                registration_errors.push(format!("{}: {error}", meta.id));
                continue;
            }
            let mut required = BTreeSet::new();
            let invalid = requirements
                .required
                .iter()
                .any(|&id| !descriptor::valid_id(id) || id == meta.id || !required.insert(id))
                || requirements
                    .conflicts
                    .iter()
                    .any(|id| !descriptor::valid_id(id) || *id == meta.id || required.contains(id))
                || descriptor
                    .optional_dependencies
                    .iter()
                    .any(|id| required.contains(id) || requirements.conflicts.contains(id))
                || descriptor.dependency_versions.iter().any(|v| {
                    !required.contains(v.id) && !descriptor.optional_dependencies.contains(&v.id)
                });
            if invalid {
                registration_errors.push(format!("{}: Invalid dependency declaration", meta.id));
                continue;
            }
            let mut command_ids = BTreeSet::new();
            if user_commands.len() > 16
                || user_commands.iter().any(|c| {
                    !descriptor::valid_id(c.id)
                        || !command_ids.insert(c.id)
                        || c.label.is_empty()
                        || c.label.len() > 128
                        || c.label.chars().any(char::is_control)
                        || !capabilities.contains(&c.capability)
                })
            {
                registration_errors.push(format!("{}: Invalid user command declaration", meta.id));
                continue;
            }
            if !local_commands::valid_specs(local_commands, capabilities)
                || !local_commands::valid_shortcuts(shortcuts, local_commands)
            {
                registration_errors.push(format!("{}: Invalid local command declaration", meta.id));
                continue;
            }
            let saved = file.plugins.get(meta.id).cloned();
            let enabled = saved
                .as_ref()
                .map(|s| s.enabled)
                .unwrap_or(meta.default_enabled);
            let mut saved = saved.unwrap_or_default();
            let mut did_migrate = false;
            if saved.schema_version != descriptor.schema_version {
                if saved.schema_version > descriptor.schema_version {
                    registration_errors.push(format!(
                        "{}: Saved schema is newer; data preserved",
                        meta.id
                    ));
                    continue;
                }
                if file.plugins.contains_key(meta.id) {
                    let mut values = saved.settings.clone();
                    let result = catch_unwind(AssertUnwindSafe(|| {
                        plugin.migrate_settings(
                            saved.schema_version,
                            descriptor.schema_version,
                            &mut values,
                        )
                    }));
                    if !matches!(result, Ok(Ok(())))
                        || defs.iter().any(|d| {
                            values
                                .get(d.key)
                                .is_some_and(|v| d.kind.validate(v).is_err())
                        })
                    {
                        registration_errors.push(format!(
                            "{}: Settings migration failed; data preserved",
                            meta.id
                        ));
                        continue;
                    }
                    let mut account_values = saved.account_settings.clone();
                    let valid_accounts = account_values.values_mut().all(|values| {
                        matches!(
                            catch_unwind(AssertUnwindSafe(|| plugin.migrate_settings(
                                saved.schema_version,
                                descriptor.schema_version,
                                values
                            ))),
                            Ok(Ok(()))
                        ) && !defs.iter().any(|d| {
                            values
                                .get(d.key)
                                .is_some_and(|v| d.kind.validate(v).is_err())
                        })
                    });
                    if !valid_accounts {
                        registration_errors.push(format!(
                            "{}: Account settings migration failed; data preserved",
                            meta.id
                        ));
                        continue;
                    }
                    saved.account_settings = account_values;
                    saved.settings = values;
                    did_migrate = true;
                }
                saved.schema_version = descriptor.schema_version;
            }
            if saved.storage_schema_version != descriptor.storage_schema_version {
                if saved.storage_schema_version > descriptor.storage_schema_version {
                    registration_errors.push(format!(
                        "{}: Saved storage schema is newer; data preserved",
                        meta.id
                    ));
                    continue;
                }
                let mut data = saved.account_data.clone();
                if !data.values_mut().all(|values| {
                    matches!(
                        catch_unwind(AssertUnwindSafe(|| plugin.migrate_storage(
                            saved.storage_schema_version,
                            descriptor.storage_schema_version,
                            values
                        ))),
                        Ok(Ok(()))
                    )
                }) {
                    registration_errors.push(format!(
                        "{}: Storage migration failed; data preserved",
                        meta.id
                    ));
                    continue;
                }
                saved.account_data = data;
                if file.plugins.contains_key(meta.id) {
                    did_migrate = true;
                }
                saved.storage_schema_version = descriptor.storage_schema_version;
            }
            if !valid_namespaces(&saved.account_data) || !valid_namespaces(&saved.account_settings)
            {
                registration_errors.push(format!("{}: Saved account namespace exceeds limits or has invalid keys; data preserved",meta.id));
                continue;
            }
            migrated |= did_migrate;
            file.plugins.remove(meta.id);
            let settings =
                PluginSettings::new(defs, saved.settings).with_accounts(saved.account_settings);
            let grants = saved.grants;
            if !saved.account_data.is_empty() {
                account_data.insert(meta.id.to_string(), saved.account_data);
            }
            by_id.insert(meta.id, entries.len());
            entries.push(Entry {
                plugin,
                meta,
                enabled: false,
                desired_enabled: enabled,
                descriptor,
                requirements,
                capabilities,
                user_commands,
                local_commands,
                shortcuts,
                hook_mask,
                event_mask,
                state: RuntimeState::Disabled,
                settings_revision: 0,
                restart_pending: false,
                runtime_settings: settings.clone(),
                settings,
                config_extra: saved.extra,
                grants,
                generation: 0,
                stats: HookStats::default(),
                metrics: Default::default(),
                last_service_error: None,
                read_fault: AtomicBool::new(false),
                crashed: None,
            });
        }
        let mut r = Self {
            entries,
            by_id,
            unknown_plugins: file.plugins,
            account_data,
            config_read_error,
            registration_errors,
            bulk_tasks: None,
            config_extra: file.extra,
            path,
            me: None,
            connection: ConnectionState::Offline,
            account_generation: 0,
            event_sequence: 0,
            last_selection: None,
            tasks: TaskPool::default(),
            task_rejections: Vec::new(),
            timers: TimerPool::default(),
            presentation: Default::default(),
            notices: Default::default(),
            theme: file.theme,
        };
        if migrated {
            if let Err(error) = r.try_save() {
                r.config_read_error = Some(format!(
                    "Settings migration could not be committed; original file preserved: {error}"
                ));
                for e in &mut r.entries {
                    e.state = RuntimeState::Failed;
                    e.crashed = Some("Config migration was not committed".into());
                }
                return r;
            }
        }
        let desired: Vec<usize> = r
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.desired_enabled)
            .map(|(i, _)| i)
            .collect();
        // Only activate a dependency when it was explicitly enabled in saved
        // preferences. Inconsistent legacy config is surfaced, not overridden.
        let requested: std::collections::BTreeSet<_> = desired.iter().copied().collect();
        let mut attempted = std::collections::BTreeSet::new();
        // Optional edges order only the selected roots; a conflicting or invalid
        // selection falls back to per-root validation and is surfaced explicitly.
        let ordered = dependencies::order_optional(
            &r.graph(),
            &r.optional_graph(),
            desired.iter().map(|&i| r.entries[i].meta.id),
        )
        .ok()
        .map(|v| {
            v.into_iter()
                .map(|id| r.by_id[id])
                .filter(|i| requested.contains(i))
                .collect::<Vec<_>>()
        })
        .unwrap_or(desired);
        for i in ordered {
            match r.plan(i) {
                Ok(plan) if plan.iter().all(|j| requested.contains(j)) => {
                    for j in plan {
                        if !r.entries[j].enabled {
                            if !attempted.insert(j) {
                                r.entries[i].crashed = Some(format!(
                                    "Required plugin {} failed to start",
                                    r.entries[j].meta.id
                                ));
                                break;
                            }
                            if let Err(err) =
                                r.activate_checked(j).and_then(|_| r.start_services(j))
                            {
                                r.entries[i].crashed = Some(err);
                                break;
                            }
                        }
                    }
                }
                Ok(_) => {
                    r.entries[i].crashed =
                        Some("Required plugin is disabled in saved settings".into())
                }
                Err(err) => r.entries[i].crashed = Some(err.to_string()),
            }
        }
        for e in &mut r.entries {
            if e.crashed.is_some() && e.state == RuntimeState::Disabled {
                e.state = RuntimeState::Failed;
            }
        }
        r
    }

    pub fn registration_errors(&self) -> &[String] {
        &self.registration_errors
    }

    pub fn config_error(&self) -> Option<&str> {
        self.config_read_error.as_deref()
    }

    /// Persist the last committed settings without truncating the previous file.
    pub fn try_save(&self) -> io::Result<()> {
        if let Some(error) = &self.config_read_error {
            return Err(io::Error::other(error.clone()));
        }
        if self.bulk_tasks.is_some() {
            return Ok(());
        }
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut plugins = self.unknown_plugins.clone();
        for e in &self.entries {
            plugins.insert(
                e.meta.id.to_string(),
                PluginConfig {
                    enabled: e.desired_enabled,
                    schema_version: e.descriptor.schema_version,
                    storage_schema_version: e.descriptor.storage_schema_version,
                    settings: e.settings.values().clone(),
                    account_settings: e.settings.account_values().clone(),
                    grants: e.grants.clone(),
                    account_data: self
                        .account_data
                        .get(e.meta.id)
                        .cloned()
                        .unwrap_or_default(),
                    extra: e.config_extra.clone(),
                },
            );
        }
        let file = ConfigFile {
            plugins,
            theme: self.theme.clone(),
            extra: self.config_extra.clone(),
        };
        let json = serde_json::to_vec_pretty(&file).map_err(io::Error::other)?;
        write_atomic(path, &json)
    }

    pub fn save(&self) {
        if let Err(e) = self.try_save() {
            log::error!("couldn't save Rencord config: {e}");
        }
    }

    fn graph(&self) -> BTreeMap<&'static str, Requirements> {
        self.entries
            .iter()
            .map(|e| (e.meta.id, e.requirements))
            .collect()
    }

    fn optional_graph(&self) -> BTreeMap<&'static str, &'static [&'static str]> {
        self.entries
            .iter()
            .map(|e| (e.meta.id, e.descriptor.optional_dependencies))
            .collect()
    }

    fn validate_versions(&self, ids: &[&str]) -> Result<(), DependencyError> {
        let selected: BTreeSet<_> = ids.iter().copied().collect();
        for id in ids {
            let entry = &self.entries[self.by_id[id]];
            for dep in entry.descriptor.dependency_versions {
                if selected.contains(dep.id)
                    && !dep
                        .range
                        .contains(self.entries[self.by_id[dep.id]].descriptor.version)
                {
                    return Err(DependencyError::Version((*id).into(), dep.id.into()));
                }
            }
        }
        Ok(())
    }

    fn plan(&self, index: usize) -> Result<Vec<usize>, DependencyError> {
        let graph = self.graph();
        let root = self.entries[index].meta.id;
        let active = self.entries.iter().filter(|e| e.enabled).map(|e| e.meta.id);
        let order = dependencies::order_optional(
            &graph,
            &self.optional_graph(),
            active.chain(std::iter::once(root)),
        )?;
        self.validate_versions(&order)?;
        Ok(dependencies::order(&graph, [root])?
            .into_iter()
            .map(|id| self.by_id[id])
            .collect())
    }

    fn active_order(&self) -> Vec<usize> {
        if self.entries.iter().all(|e| {
            !e.active()
                || (e.requirements.required.is_empty()
                    && e.descriptor.optional_dependencies.is_empty())
        }) {
            return self
                .entries
                .iter()
                .enumerate()
                .filter(|(_, e)| e.active())
                .map(|(i, _)| i)
                .collect();
        }
        let graph = self.graph();
        let roots = self.entries.iter().filter(|e| e.enabled).map(|e| e.meta.id);
        dependencies::order_optional(&graph, &self.optional_graph(), roots)
            .map(|v| {
                v.into_iter()
                    .map(|id| self.by_id[id])
                    .filter(|&i| self.entries[i].active())
                    .collect()
            })
            .unwrap_or_else(|_| {
                self.entries
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| e.active())
                    .map(|(i, _)| i)
                    .collect()
            })
    }

    fn activate_checked(&mut self, i: usize) -> Result<(), String> {
        if let Some(dep) = self.entries[i]
            .requirements
            .required
            .iter()
            .find(|id| self.enabled(id).is_none())
        {
            return Err(format!("Required plugin {dep} is not running"));
        }
        self.entries[i].activate(self.me)
    }

    fn dependent_of(&self, id: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.enabled && e.requirements.required.contains(&id))
            .map(|e| e.meta.id)
    }

    fn reconcile_dependencies(&mut self) {
        // Iterate to a fixed point: a quarantined prerequisite invalidates
        // the entire dependent chain before another event is delivered.
        loop {
            let invalid = self.entries.iter().position(|e| {
                e.enabled
                    && e.requirements
                        .required
                        .iter()
                        .any(|id| self.enabled(id).is_none())
            });
            let Some(i) = invalid else { break };
            let _ = self.entries[i].deactivate(self.me);
            self.entries[i].state = RuntimeState::Failed;
            self.entries[i].crashed =
                Some("Required plugin stopped; re-enable after recovery".into());
        }
    }

    /// Reinitialize active plugins when identity changes; reconnects for the
    /// same user do not restart them. Old-account cleanup sees the old ID.
    pub fn set_me(&mut self, me: Option<Id>) {
        self.drain_read_faults();
        if self.me == me {
            return;
        }
        self.tasks.cancel_invalid(|_| false);
        self.timers.cancel_invalid(|_| false);
        self.task_rejections.clear();
        self.presentation.retain(|_| false);
        let old = self.me;
        let active = self.active_order();
        let mut restart = Vec::new();
        for &i in active.iter().rev() {
            if self.entries[i].deactivate(old).is_ok() {
                restart.push(i);
            }
        }
        self.me = me;
        if me.is_none() || old.is_some() {
            self.connection = ConnectionState::Offline;
        }
        for entry in &mut self.entries {
            entry.settings.set_account(me);
        }
        self.account_generation = self.account_generation.wrapping_add(1);
        self.last_selection = None;
        for i in restart.into_iter().rev() {
            if let Err(error) = self
                .activate_checked(i)
                .and_then(|_| self.start_services(i))
            {
                if self.entries[i].state != RuntimeState::Quarantined {
                    self.entries[i].state = RuntimeState::Failed;
                }
                self.entries[i].crashed = Some(error);
            }
        }
        self.dispatch(
            Event::AccountChanged {
                signed_in: me.is_some(),
            },
            None,
        );
    }

    pub fn account_generation(&self) -> u64 {
        self.account_generation
    }

    pub fn connection_state(&self) -> ConnectionState {
        self.connection
    }

    pub fn has_event_interest(&self, event: Event) -> bool {
        self.entries
            .iter()
            .any(|e| e.active() && e.event_mask.contains(event))
    }

    /// Host lifecycle change; duplicate notifications are suppressed.
    pub fn set_connection(&mut self, state: ConnectionState) {
        if state == ConnectionState::Ready && self.me.is_none() {
            return;
        }
        if self.connection == state {
            return;
        }
        self.connection = state;
        self.dispatch(Event::ConnectionChanged { state }, None);
    }

    pub fn needs_presentation_recheck(&self, event: Event) -> bool {
        !self.presentation.is_empty()
            && matches!(
                event,
                Event::PermissionsChanged { .. }
                    | Event::ChannelChanged { .. }
                    | Event::GuildChanged { .. }
                    | Event::GuildListChanged
                    | Event::ChannelListChanged
                    | Event::MessageHistoryChanged { .. }
                    | Event::StoreRefreshed
                    | Event::RolesChanged { .. }
                    | Event::MembersChanged { .. }
            )
    }

    pub fn dispatch(&mut self, event: Event, store: Option<&dyn StoreView>) {
        if self.needs_presentation_recheck(event) {
            if let Some(view) =
                store.filter(|v| self.me.is_some() && v.current_user().map(|u| u.id) == self.me)
            {
                self.presentation.retain_visible(view);
            }
        }
        self.drain_read_faults();
        if !self
            .entries
            .iter()
            .any(|e| e.active() && e.event_mask.contains(event))
        {
            return;
        }
        match event {
            Event::AccountChanged { signed_in } if signed_in != self.me.is_some() => return,
            Event::ConnectionChanged { state } if state != self.connection => return,
            _ => {}
        }
        if !matches!(
            event,
            Event::AccountChanged { .. } | Event::ConnectionChanged { .. }
        ) {
            let Some(view) = store else { return };
            if self.me.is_none() || view.current_user().map(|user| user.id) != self.me {
                return;
            }
            let authorized = match event {
                Event::SelectionChanged { guild, channel } => {
                    guild == view.selected_guild() && channel == view.selected_channel()
                }
                Event::MessageCreated { channel, message }
                | Event::MessageUpdated { channel, message }
                | Event::MessageClicked {
                    channel, message, ..
                } => view.message(channel, message).is_some(),
                Event::MessageDeleted { channel, .. }
                | Event::ChannelChanged { channel }
                | Event::TypingChanged { channel }
                | Event::VoiceChanged { channel } => view.channel(channel).is_some(),
                Event::ReadStateChanged { channel } => view.read_state(channel).is_some(),
                Event::GuildChanged { guild }
                | Event::RolesChanged { guild }
                | Event::MembersChanged { guild }
                | Event::ExpressionsChanged { guild } => view.guild(guild).is_some(),
                Event::RelationshipChanged { user } => view.relationship(user).is_some(),
                Event::PresenceChanged { user } => view.presence(user).is_some(),
                Event::ReactionChanged { channel, message } => {
                    view.message(channel, message).is_some()
                }
                Event::MessageHistoryChanged { channel } => view
                    .collection(
                        crate::query::Collection::Messages { channel },
                        crate::query::PageRequest {
                            after: None,
                            limit: 0,
                        },
                    )
                    .is_some(),
                Event::ProfileChanged { user, guild } => view.profile(user, guild).is_some(),
                Event::PermissionsChanged { guild } => view.guild(guild).is_some(),
                Event::ScheduledEventsChanged { guild } => view.guild(guild).is_some(),
                Event::VoiceConnectionChanged { channel } => channel.is_none_or(|id| {
                    view.voice(id)
                        .is_some_and(|v| v.participants.contains(&self.me.unwrap()))
                }),
                Event::Ready { .. } => self.connection == ConnectionState::Ready,
                Event::ClientPreferencesChanged => view.client_preferences().is_some(),
                Event::OwnMediaStateChanged => true,
                Event::DraftChanged { channel } => {
                    view.selected_channel() == Some(channel)
                        && view.draft().is_some_and(|d| d.channel == channel)
                }
                Event::ChannelListChanged
                | Event::GuildListChanged
                | Event::RelationshipListChanged
                | Event::AccountSettingsChanged
                | Event::StoreRefreshed
                | Event::ThemeChanged => true,
                Event::AccountChanged { .. } | Event::ConnectionChanged { .. } => unreachable!(),
            };
            if !authorized {
                return;
            }
        }
        // Lifecycle callbacks never borrow a view supplied for another account.
        let store = if matches!(
            event,
            Event::AccountChanged { .. } | Event::ConnectionChanged { .. }
        ) {
            None
        } else {
            store
        };
        self.event_sequence = self.event_sequence.wrapping_add(1);
        for i in self.active_order() {
            if !self.entries[i].active() || !self.entries[i].event_mask.contains(event) {
                continue;
            }
            self.scoped(i, CallbackPhase::Event, store, |p, cx| {
                p.on_event(cx, event)
            });
        }
    }

    fn start_services(&mut self, index: usize) -> Result<(), String> {
        self.scoped(index, CallbackPhase::Started, None, |p, cx| {
            p.on_started(cx)
        })
        .ok_or_else(|| {
            self.entries[index]
                .crashed
                .clone()
                .unwrap_or_else(|| "Plugin startup callback failed".into())
        })
    }

    /// Call one active plugin with bounded staging buffers. No effects are
    /// committed after panic, quarantine or scope invalidation.
    fn scoped<R>(
        &mut self,
        index: usize,
        phase: CallbackPhase,
        store: Option<&dyn StoreView>,
        callback: impl FnOnce(&mut dyn Plugin, &ServiceContext<'_>) -> R,
    ) -> Option<R> {
        if !self.entries.get(index)?.active() {
            return None;
        }
        let scope = Scope {
            plugin: index,
            account: self.account_generation,
            activation: self.entries[index].generation,
        };
        let writes = RefCell::new(Vec::new());
        let clear_storage = Cell::new(false);
        let tasks = RefCell::new(Vec::new());
        let timers = RefCell::new(Vec::new());
        let annotations = RefCell::new(Vec::new());
        let notice_requests = RefCell::new(Vec::new());
        let notice_allowed =
            self.me.is_some() && self.granted(index, Capability::LocalNotification);
        let me = self.me;
        let storage_allowed = me.is_some() && self.granted(index, Capability::AccountStorage);
        let data = if storage_allowed {
            self.account_data
                .get(self.entries[index].meta.id)
                .and_then(|d| d.get(&me.unwrap().to_string()))
        } else {
            None
        };
        let sequence = self.event_sequence;
        let connection = self.connection;
        let result = self.entries[index].guarded(phase.into(), me, None, |p, cx| {
            Some(callback(
                p,
                &EventContext {
                    plugin: cx.settings,
                    me,
                    activation: scope.activation,
                    phase,
                    connection,
                    account_generation: scope.account,
                    sequence,
                    store,
                    data,
                    storage_allowed,
                    writes: &writes,
                    clear_storage: &clear_storage,
                    tasks: &tasks,
                    timers: &timers,
                    annotations: &annotations,
                    notice_requests: &notice_requests,
                    notice_allowed,
                },
            ))
        });
        if !self.scope_valid(scope) {
            self.reconcile_dependencies();
            self.cancel_stale_tasks();
            return None;
        }
        let result = result?;
        let writes = writes.into_inner();
        if (clear_storage.get() || !writes.is_empty())
            && self
                .storage_transaction(index, writes, clear_storage.get())
                .is_err()
        {
            self.entries[index].last_service_error = Some("Account storage write rejected");
            // A failed persisted write must not launch related staged work.
            return Some(result);
        }
        for request in notice_requests.into_inner() {
            if let Err(error) = self.notices.apply(scope, request, Instant::now()) {
                self.entries[index].last_service_error = Some(error);
            }
        }
        for request in annotations.into_inner() {
            if let Err(error) = self.presentation.apply(scope, request) {
                self.entries[index].last_service_error = Some(error);
            }
        }
        for request in timers.into_inner() {
            if let Err(error) = self.timers.apply(scope, request, Instant::now()) {
                self.entries[index].last_service_error = Some(error);
            }
        }
        for request in tasks.into_inner() {
            if let Some(queue) = self.bulk_tasks.as_mut() {
                if queue.len() < 16 {
                    queue.push((scope, request));
                } else {
                    self.entries[index].last_service_error =
                        Some("Bulk startup task quota exceeded");
                }
                continue;
            }
            let tag = request.tag;
            if let Err(error) = self.tasks.submit(scope, request) {
                // Defer failures to next poll, never recursively invoke a plugin.
                if self.task_rejections.len() < 32 {
                    self.task_rejections.push((
                        scope,
                        TaskResult {
                            tag,
                            result: Err(error),
                        },
                    ));
                } else {
                    self.entries[index].last_service_error = Some("Task rejection queue full");
                }
            }
        }
        Some(result)
    }

    fn scope_valid(&self, scope: Scope) -> bool {
        scope.account == self.account_generation
            && self
                .entries
                .get(scope.plugin)
                .is_some_and(|e| e.active() && e.generation == scope.activation)
    }

    fn drain_read_faults(&mut self) {
        let mut changed = false;
        for e in &mut self.entries {
            if e.enabled && e.read_fault.swap(false, Ordering::Relaxed) {
                e.stats.panics = e.stats.panics.saturating_add(1);
                let _ = e.deactivate(self.me);
                e.state = RuntimeState::Quarantined;
                e.crashed = Some("Plugin panicked in a read-only UI hook".into());
                changed = true;
            }
        }
        if changed {
            self.reconcile_dependencies();
            self.cancel_stale_tasks();
        }
    }

    fn cancel_stale_tasks(&mut self) {
        let entries = &self.entries;
        let account = self.account_generation;
        let valid = |scope: Scope| {
            scope.account == account
                && entries
                    .get(scope.plugin)
                    .is_some_and(|e| e.active() && e.generation == scope.activation)
        };
        self.tasks.cancel_invalid(valid);
        self.timers.cancel_invalid(valid);
        self.presentation.retain(valid);
        self.notices.retain(valid);
        self.task_rejections.retain(|(scope, _)| valid(*scope));
    }

    fn deliver_task(&mut self, scope: Scope, result: TaskResult) {
        if !self.scope_valid(scope) {
            return;
        }
        self.scoped(scope.plugin, CallbackPhase::TaskResult, None, |p, cx| {
            p.on_task_result_scoped(cx, result)
        });
    }

    /// Called on the native UI thread; rejected jobs are delivered without recursion.
    pub fn poll_tasks(&mut self) -> bool {
        self.drain_read_faults();
        self.cancel_stale_tasks();
        let mut results = std::mem::take(&mut self.task_rejections);
        results.extend(self.tasks.poll(Instant::now()));
        for (scope, result) in results {
            self.deliver_task(scope, result);
        }
        self.tasks.has_pending() || !self.task_rejections.is_empty()
    }

    pub fn pending_tasks(&self, index: usize) -> usize {
        self.tasks.pending_for(index)
    }

    pub fn pending_timers(&self, index: usize) -> usize {
        self.timers.pending_for(index)
    }

    /// Native update loop: only schedule repaint when there is pending work.
    pub fn visible_notices(&self) -> Vec<notices::RenderedNotice> {
        let now = Instant::now();
        let mut items: Vec<_> = self
            .notices
            .visible(now)
            .filter(|(token, _)| {
                self.scope_valid(token.scope)
                    && self.granted(token.scope.plugin, Capability::LocalNotification)
            })
            .map(|(token, spec)| notices::RenderedNotice {
                token,
                plugin: self.entries[token.scope.plugin].meta.id,
                text: spec.text.clone(),
                tone: spec.tone,
                action: self.notices.action(token, now).cloned(),
            })
            .collect();
        items.sort_by_key(|n| {
            std::cmp::Reverse(match n.tone {
                services::Tone::Danger => 4,
                services::Tone::Warning => 3,
                services::Tone::Caution => 2,
                services::Tone::Normal => 1,
                services::Tone::Muted => 0,
            })
        });
        items.truncate(4);
        items
    }
    /// Resolve only the originating plugin's current command. The host then
    /// runs the ordinary command/approval path, never a direct notice effect.
    pub fn notice_command(
        &self,
        token: notices::NoticeToken,
        store: &dyn StoreView,
    ) -> Option<(MenuTarget, CommandToken)> {
        if !self.scope_valid(token.scope)
            || !self.granted(token.scope.plugin, Capability::LocalNotification)
        {
            return None;
        }
        let action = self.notices.action(token, Instant::now())?;
        let command = self
            .menu_commands(action.target, store)
            .into_iter()
            .find(|c| c.index == token.scope.plugin && c.command.id == action.command)?;
        Some((action.target, command))
    }
    pub fn dismiss_notice(&mut self, token: notices::NoticeToken) {
        self.notices.dismiss(token);
    }

    pub fn poll_services(&mut self) -> Option<Duration> {
        self.poll_services_at(Instant::now())
    }

    fn poll_services_at(&mut self, now: Instant) -> Option<Duration> {
        let tasks_pending = self.poll_tasks();
        self.cancel_stale_tasks();
        for (scope, tag) in self.timers.due(now) {
            if scope.account != self.account_generation
                || !self
                    .entries
                    .get(scope.plugin)
                    .is_some_and(|e| e.active() && e.generation == scope.activation)
            {
                continue;
            }
            self.scoped(scope.plugin, CallbackPhase::Timer, None, |p, cx| {
                p.on_timer_scoped(cx, tag)
            });
        }
        self.notices.expire(now);
        let delay = self
            .timers
            .next_delay(now)
            .into_iter()
            .chain(self.notices.next_delay(now))
            .min();
        if tasks_pending || self.tasks.has_pending() || !self.task_rejections.is_empty() {
            Some(
                delay
                    .unwrap_or(Duration::from_millis(50))
                    .min(Duration::from_millis(50)),
            )
        } else {
            delay
        }
    }

    pub fn dispatch_selection(&mut self, store: &dyn StoreView) {
        if self.me.is_none() || store.current_user().map(|user| user.id) != self.me {
            return;
        }
        let selection = (store.selected_guild(), store.selected_channel());
        if self.last_selection == Some(selection) {
            return;
        }
        self.last_selection = Some(selection);
        self.dispatch(
            Event::SelectionChanged {
                guild: selection.0,
                channel: selection.1,
            },
            Some(store),
        );
    }

    /// Stop all active plugins in reverse dependency order.
    pub fn shutdown(&mut self) {
        self.drain_read_faults();
        self.tasks.cancel_invalid(|_| false);
        self.timers.cancel_invalid(|_| false);
        self.task_rejections.clear();
        self.presentation.retain(|_| false);
        for i in self.active_order().into_iter().rev() {
            let _ = self.entries[i].deactivate(self.me);
        }
    }

    pub fn preview_enable(&self, index: usize) -> Result<Vec<usize>, String> {
        if self.entries.get(index).is_none() {
            return Err("Unknown plugin".into());
        }
        self.plan(index).map_err(|e| e.to_string()).map(|p| {
            p.into_iter()
                .filter(|&i| !self.entries[i].active())
                .collect()
        })
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The plugin with this id, if it's enabled (for features the client
    /// implements itself, like MessageSelect).
    pub fn enabled(&self, id: &str) -> Option<&Entry> {
        self.entry(id).filter(|e| e.active())
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.by_id
            .get(id)
            .and_then(|index| self.entries.get(*index))
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> Result<(), String> {
        self.drain_read_faults();
        let me = self.me;
        let e = self.entries.get(index).ok_or("Unknown plugin")?;
        if e.desired_enabled == enabled && e.active() == enabled {
            return Ok(());
        }
        let previous = e.desired_enabled;
        if enabled {
            if let Some(error) = &self.config_read_error {
                return Err(error.clone());
            }
            let plan = self.plan(index).map_err(|e| e.to_string())?;
            if let Some(i) = plan
                .iter()
                .copied()
                .find(|&i| i != index && !self.entries[i].enabled)
            {
                return Err(format!(
                    "Enable required plugin {} first",
                    self.entries[i].meta.id
                ));
            }
            self.activate_checked(index)?;
            self.entries[index].desired_enabled = true;
            if let Err(error) = self.try_save() {
                self.entries[index].desired_enabled = previous;
                let _ = self.entries[index].deactivate(me);
                self.cancel_stale_tasks();
                return Err(error.to_string());
            }
            self.start_services(index)?;
        } else {
            if let Some(id) = self.dependent_of(e.meta.id) {
                return Err(DependencyError::RequiredBy(id.into()).to_string());
            }
            self.entries[index].desired_enabled = false;
            let stopped = if self.entries[index].enabled {
                self.entries[index].deactivate(me)
            } else {
                Ok(())
            };
            self.cancel_stale_tasks();
            let saved = self
                .try_save()
                .map_err(|e| format!("Disabled for this session; could not save: {e}"));
            stopped?;
            saved?;
        }
        Ok(())
    }

    /// Confirmed dependency enable transaction. The selection must explicitly
    /// contain all missing prerequisites. No file is committed or worker job
    /// submitted until all selected startup callbacks have succeeded.
    pub fn enable_batch(&mut self, indices: &[usize]) -> Result<(), String> {
        self.drain_read_faults();
        if let Some(error) = &self.config_read_error {
            return Err(error.clone());
        }
        if indices.len() > self.entries.len() {
            return Err("Invalid bulk selection".into());
        }
        let selected: BTreeSet<_> = indices.iter().copied().collect();
        if selected.iter().any(|&i| i >= self.entries.len()) {
            return Err("Unknown plugin".into());
        }
        let roots: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(i, e)| e.active() || selected.contains(i))
            .map(|(_, e)| e.meta.id)
            .collect();
        let order = dependencies::order_optional(&self.graph(), &self.optional_graph(), roots)
            .map_err(|e| e.to_string())?;
        self.validate_versions(&order).map_err(|e| e.to_string())?;
        let start: Vec<_> = order
            .into_iter()
            .map(|id| self.by_id[id])
            .filter(|&i| !self.entries[i].active())
            .collect();
        if start.iter().any(|i| !selected.contains(i)) {
            return Err("Confirm all required plugins first".into());
        }
        if start.is_empty() {
            return Ok(());
        }
        let previous_data = self.account_data.clone();
        let desired: Vec<_> = start
            .iter()
            .map(|&i| (i, self.entries[i].desired_enabled))
            .collect();
        self.bulk_tasks = Some(Vec::new());
        let mut activated = Vec::new();
        let attempt = (|| {
            for &i in &start {
                self.entries[i].last_service_error = None;
                self.activate_checked(i)?;
                activated.push(i);
                self.start_services(i)?;
                if let Some(error) = self.entries[i].last_service_error {
                    return Err(error.to_string());
                }
                self.entries[i].desired_enabled = true;
            }
            Ok::<(), String>(())
        })();
        let tasks = self.bulk_tasks.take().unwrap_or_default();
        let committed = attempt.and_then(|()| self.try_save().map_err(|e| e.to_string()));
        if let Err(error) = committed {
            self.account_data = previous_data;
            for (i, wanted) in desired {
                self.entries[i].desired_enabled = wanted;
            }
            let mut cleanup_failed = false;
            for i in activated.into_iter().rev() {
                if self.entries[i].enabled && self.entries[i].deactivate(self.me).is_err() {
                    cleanup_failed = true;
                }
            }
            self.cancel_stale_tasks();
            return Err(if cleanup_failed {
                format!("{error}; rollback cleanup failed (plugin quarantined)")
            } else {
                error
            });
        }
        for (scope, request) in tasks {
            let tag = request.tag;
            if let Err(error) = self.tasks.submit(scope, request) {
                if self.task_rejections.len() < 32 {
                    self.task_rejections.push((
                        scope,
                        TaskResult {
                            tag,
                            result: Err(error),
                        },
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn disable_batch(&mut self, indices: &[usize]) -> Result<(), String> {
        self.drain_read_faults();
        let selected: BTreeSet<_> = indices.iter().copied().collect();
        if selected.iter().any(|&i| i >= self.entries.len()) {
            return Err("Unknown plugin".into());
        }
        for (i, e) in self.entries.iter().enumerate() {
            if e.active()
                && !selected.contains(&i)
                && e.requirements
                    .required
                    .iter()
                    .any(|id| self.by_id.get(id).is_some_and(|dep| selected.contains(dep)))
            {
                return Err(DependencyError::RequiredBy(e.meta.id.into()).to_string());
            }
        }
        let previous: Vec<_> = selected
            .iter()
            .map(|&i| (i, self.entries[i].desired_enabled))
            .collect();
        for &(i, _) in &previous {
            self.entries[i].desired_enabled = false;
        }
        if let Err(error) = self.try_save() {
            for (i, wanted) in previous {
                self.entries[i].desired_enabled = wanted;
            }
            return Err(error.to_string());
        }
        let mut errors = Vec::new();
        for i in self
            .active_order()
            .into_iter()
            .rev()
            .filter(|i| selected.contains(i))
        {
            if let Err(error) = self.entries[i].deactivate(self.me) {
                errors.push(error);
            }
        }
        self.cancel_stale_tasks();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "All selected plugins disabled; cleanup errors: {}",
                errors.join("; ")
            ))
        }
    }

    pub fn restart(&mut self, index: usize) -> Result<(), String> {
        let e = self.entries.get(index).ok_or("Unknown plugin")?;
        if !e.enabled {
            if e.desired_enabled {
                return self.set_enabled(index, true);
            }
            return Err("Enable the plugin before restarting it".into());
        }
        if let Some(id) = self.dependent_of(e.meta.id) {
            return Err(DependencyError::RequiredBy(id.into()).to_string());
        }
        let stopped = self.entries[index].deactivate(self.me);
        self.cancel_stale_tasks();
        stopped?;
        self.activate_checked(index)?;
        self.start_services(index)
    }

    pub fn granted(&self, index: usize, capability: Capability) -> bool {
        self.entries
            .get(index)
            .is_some_and(|e| e.capabilities.contains(&capability) && e.grants.contains(&capability))
    }

    pub fn set_grant(
        &mut self,
        index: usize,
        capability: Capability,
        allowed: bool,
    ) -> Result<(), String> {
        let entry = self.entries.get_mut(index).ok_or("Unknown plugin")?;
        if !entry.capabilities.contains(&capability) {
            return Err("Capability not declared by plugin".into());
        }
        let previous = entry.grants.clone();
        if allowed {
            entry.grants.insert(capability);
        } else {
            entry.grants.remove(&capability);
        }
        let saved = self.try_save();
        if !allowed && previous.contains(&capability) {
            self.entries[index].generation = self.entries[index].generation.wrapping_add(1);
            self.cancel_stale_tasks();
        }
        if let Err(err) = saved {
            if allowed {
                self.entries[index].grants = previous;
                return Err(err.to_string());
            }
            return Err(format!("Revoked for this session; could not save: {err}"));
        }
        Ok(())
    }

    /// Commands are namespaced by plugin, account generation and activation.
    /// The host must only pass a user from its visible native menu.
    pub fn user_commands(&self, target: UserTarget) -> Vec<(usize, u64, u64, UserCommand)> {
        if self.me.is_none() || target.user.0 == 0 {
            return Vec::new();
        }
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.active())
            .flat_map(|(i, e)| {
                e.user_commands
                    .iter()
                    .filter(move |c| {
                        c.capability != Capability::LocalPreferenceWrite
                            && self.granted(i, c.capability)
                    })
                    .take(16)
                    .cloned()
                    .map(move |c| (i, self.account_generation, e.generation, c))
            })
            .take(32)
            .collect()
    }

    pub fn run_user_command(
        &mut self,
        index: usize,
        account: u64,
        activation: u64,
        command: &str,
        target: UserTarget,
    ) -> Option<HostAction> {
        self.drain_read_faults();
        if self.me.is_none() || self.account_generation != account || target.user.0 == 0 {
            return None;
        }
        let entry = self.entries.get(index)?;
        if !entry.enabled || entry.generation != activation {
            return None;
        }
        let cap = entry
            .user_commands
            .iter()
            .find(|c| c.id == command)?
            .capability;
        if cap == Capability::LocalPreferenceWrite || !self.granted(index, cap) {
            return None;
        }
        let result = self
            .scoped(index, CallbackPhase::Command, None, |p, cx| {
                p.run_user_command_scoped(cx, command, target)
            })
            .flatten();
        self.reconcile_dependencies();
        self.cancel_stale_tasks();
        result.filter(|action| {
            action.capability() == cap && action.validate() && self.granted(index, cap)
        })
    }

    pub fn local_suggestions(
        &self,
        input: &str,
        store: &dyn StoreView,
    ) -> Vec<local_commands::Suggestion> {
        if !local_commands::is_local(input)
            || self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
        {
            return Vec::new();
        }
        let needle = input.trim_start().to_ascii_lowercase();
        let mut out = Vec::new();
        for (index, e) in self.entries.iter().enumerate() {
            if !e.active() {
                continue;
            }
            for spec in e.local_commands {
                if spec.capability.is_some_and(|c| !self.granted(index, c)) {
                    continue;
                }
                let cmd = format!("/rencord {} {}", e.meta.id, spec.path);
                if cmd.to_ascii_lowercase().starts_with(&needle) {
                    out.push(local_commands::Suggestion {
                        command: cmd,
                        description: spec.description,
                    });
                    if out.len() == 32 {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// Return the one active, granted command bound to this function key.
    /// A collision is deliberately unavailable instead of picking a winner.
    pub fn shortcut_command(&self, key: u8, store: &dyn StoreView) -> Option<String> {
        if self.me.is_none() || store.current_user().map(|u| u.id) != self.me {
            return None;
        }
        store.channel(store.selected_channel()?)?;
        let mut result = None;
        for (i, e) in self.entries.iter().enumerate() {
            if !e.active() {
                continue;
            }
            for shortcut in e.shortcuts.iter().filter(|s| s.function_key == key) {
                let spec = e.local_commands.iter().find(|c| c.path == shortcut.path)?;
                if spec.capability.is_some_and(|cap| !self.granted(i, cap)) {
                    continue;
                }
                if result.is_some() {
                    return None;
                }
                result = Some(format!("/rencord {} {}", e.meta.id, spec.path));
            }
        }
        result
    }

    pub fn run_local_command(
        &mut self,
        input: &str,
        channel: Id,
        store: &dyn StoreView,
    ) -> Result<local_commands::LocalResult, String> {
        use local_commands::LocalResult;
        self.drain_read_faults();
        if !local_commands::is_local(input)
            || self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || store.selected_channel() != Some(channel)
            || store.channel(channel).is_none()
        {
            return Err("Local command context unavailable".into());
        }
        let words = local_commands::tokenize(input.trim())?;
        let plugin = words.get(1).ok_or("Use /rencord Plugin command")?;
        let index = *self.by_id.get(plugin.as_str()).ok_or("Unknown plugin")?;
        let entry = &self.entries[index];
        if !entry.active() {
            return Err("Plugin is not running".into());
        }
        let first = words.get(2).ok_or("Missing command")?;
        let two = words.get(3).map(|w| format!("{first} {w}"));
        let spec = entry
            .local_commands
            .iter()
            .find(|s| two.as_deref() == Some(s.path))
            .or_else(|| entry.local_commands.iter().find(|s| s.path == first))
            .copied()
            .ok_or("Unknown local command")?;
        if spec.capability.is_some_and(|c| !self.granted(index, c)) {
            return Err("Command capability not granted".into());
        }
        let count = if spec.path.contains(' ') { 4 } else { 3 };
        let args = local_commands::arguments(&spec, &words[count..], store)?;
        let result = self
            .scoped(index, CallbackPhase::Command, Some(store), |p, cx| {
                p.run_local_command(cx, spec.path, &args)
            })
            .ok_or("Command failed")?;
        match &result {
            LocalResult::Text(s) if s.len() > 256 || s.chars().any(char::is_control) => {
                Err("Invalid local command result".into())
            }
            LocalResult::Action(a)
                if spec.capability != Some(a.capability())
                    || !self.granted(index, a.capability())
                    || !a.validate() =>
            {
                Err("Unauthorized command result".into())
            }
            _ => Ok(result),
        }
    }

    /// Build bounded native context-menu contributions for a current authorized target.
    pub fn menu_commands(&self, target: MenuTarget, store: &dyn StoreView) -> Vec<CommandToken> {
        if self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || !target.visible(store)
        {
            return Vec::new();
        }
        let mut result = Vec::new();
        'plugins: for (index, entry) in self.entries.iter().enumerate() {
            if !entry.active() {
                continue;
            }
            let commands = entry.read(HookKind::Menu, self.me, Vec::new(), |p, cx| {
                p.menu_commands(cx, target)
            });
            let mut seen = BTreeSet::new();
            for command in commands.into_iter().take(16) {
                if !command.valid()
                    || !seen.insert(command.id)
                    || !self.granted(index, command.capability)
                {
                    continue;
                }
                let group = entry.read(
                    HookKind::MenuGroup,
                    self.me,
                    commands::MenuGroup::General,
                    |p, cx| p.menu_group(cx, target, command.id),
                );
                if !entry.active() {
                    break;
                }
                result.push(CommandToken {
                    index,
                    account: self.account_generation,
                    generation: entry.generation,
                    target,
                    command,
                    group,
                });
                if result.len() == 32 {
                    break 'plugins;
                }
            }
        }
        result.retain(|token| self.entries[token.index].active());
        result.sort_by_key(|token| token.group);
        result
    }

    /// Revalidate the exact target, activation, capability, and command declaration on click.
    pub fn run_menu_command(
        &mut self,
        token: CommandToken,
        target: MenuTarget,
        store: &dyn StoreView,
    ) -> Option<HostAction> {
        self.drain_read_faults();
        if token.target != target
            || token.account != self.account_generation
            || self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || !target.visible(store)
        {
            return None;
        }
        let entry = self.entries.get(token.index)?;
        if !entry.active()
            || entry.generation != token.generation
            || !self.granted(token.index, token.command.capability)
        {
            return None;
        }
        let offered = self.invoke(token.index, HookKind::Menu, |p, cx| {
            p.menu_commands(cx, target)
        })?;
        if !offered.into_iter().take(16).any(|c| c == token.command) {
            return None;
        }
        let action =
            self.scoped(token.index, CallbackPhase::Command, Some(store), |p, cx| {
                p.run_menu_command_scoped(cx, target, token.command.id)
            })??;
        (action.capability() == token.command.capability
            && action.validate()
            && self.granted(token.index, token.command.capability))
        .then_some(action)
    }

    /// Execute a preference command through a separate, host-owned confirmation
    /// path. Other command types continue using run_menu_command.
    pub fn request_preference(
        &mut self,
        token: CommandToken,
        target: MenuTarget,
        store: &dyn StoreView,
    ) -> Option<services::PreferenceApproval> {
        if token.command.capability != Capability::LocalPreferenceWrite {
            return None;
        }
        let HostAction::RequestPreference(change) = self.run_menu_command(token, target, store)?
        else {
            return None;
        };
        let previous = change.key.read(store.client_preferences()?);
        if previous == change.value {
            return None;
        }
        Some(services::PreferenceApproval {
            index: token.index,
            account: token.account,
            activation: token.generation,
            target,
            change,
            previous,
            expires: Instant::now() + Duration::from_secs(60),
        })
    }

    pub fn preference_requester(&self, ticket: &services::PreferenceApproval) -> Option<&str> {
        let e = self.entries.get(ticket.index)?;
        (self.account_generation == ticket.account
            && e.active()
            && e.generation == ticket.activation
            && self.granted(ticket.index, Capability::LocalPreferenceWrite)
            && Instant::now() < ticket.expires)
            .then_some(e.meta.name)
    }

    /// Consumes the ticket after a real host confirmation. Rechecks the
    /// capability, target, account and current value, preventing stale writes.
    pub fn confirm_preference(
        &mut self,
        ticket: services::PreferenceApproval,
        store: &dyn StoreView,
    ) -> Option<services::PreferenceChange> {
        self.drain_read_faults();
        self.preference_requester(&ticket)?;
        if self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || !ticket.target.visible(store)
            || ticket.change.key.read(store.client_preferences()?) != ticket.previous
        {
            return None;
        }
        Some(ticket.change)
    }

    pub fn request_desktop(
        &mut self,
        token: CommandToken,
        target: MenuTarget,
        store: &dyn StoreView,
    ) -> Option<desktop::Approval> {
        if !matches!(
            token.capability(),
            Capability::UserFileImport
                | Capability::UserFileExport
                | Capability::Navigate
                | Capability::ExternalHttp
                | Capability::LocalDialog
                | Capability::WindowAttention
                | Capability::DesktopNotification
        ) {
            return None;
        }
        let HostAction::Desktop(request) = self.run_menu_command(token, target, store)? else {
            return None;
        };
        if let desktop::Request::NavigateChannel { channel } = &request {
            store.channel(*channel)?;
        }
        Some(desktop::Approval {
            index: token.index,
            account: token.account,
            activation: token.generation,
            target,
            request,
            expires: Instant::now() + Duration::from_secs(60),
        })
    }
    pub fn desktop_requester(&self, ticket: &desktop::Approval) -> Option<&str> {
        let e = self.entries.get(ticket.index)?;
        (self.account_generation == ticket.account
            && e.active()
            && e.generation == ticket.activation
            && self.granted(ticket.index, ticket.request.capability())
            && Instant::now() < ticket.expires)
            .then_some(e.meta.name)
    }
    pub fn desktop_authorized(&self, ticket: &desktop::Approval, store: &dyn StoreView) -> bool {
        self.desktop_requester(ticket).is_some()
            && self.me.is_some()
            && store.current_user().map(|u| u.id) == self.me
            && ticket.target.visible(store)
            && match &ticket.request {
                desktop::Request::NavigateChannel { channel } => store.channel(*channel).is_some(),
                _ => true,
            }
    }
    pub fn complete_desktop(&mut self, ticket: desktop::Approval, value: desktop::ResultValue) {
        self.drain_read_faults();
        if self.desktop_requester(&ticket).is_none() {
            return;
        }
        let value = if ticket.request.accepts(&value) {
            value
        } else {
            desktop::ResultValue::Failed
        };
        let result = desktop::Result {
            tag: ticket.request.tag().to_owned(),
            value,
        };
        self.scoped(ticket.index, CallbackPhase::TaskResult, None, |p, cx| {
            p.on_desktop_result(cx, result)
        });
    }
    /// Submit a reviewed host job to the existing shared worker. Results are
    /// scoped to the activation and account; no new per-plugin thread.
    pub fn submit_desktop_job(
        &mut self,
        ticket: desktop::Approval,
        store: &dyn StoreView,
        request: tasks::TaskRequest,
    ) -> Result<(), String> {
        if !matches!(
            ticket.request,
            desktop::Request::GitHubRepository { .. } | desktop::Request::OsNotification { .. }
        ) || request.tag != ticket.request.tag()
            || !self.desktop_authorized(&ticket, store)
        {
            return Err("Desktop request no longer authorized".into());
        }
        let scope = Scope {
            plugin: ticket.index,
            account: ticket.account,
            activation: ticket.activation,
        };
        self.tasks
            .submit(scope, request)
            .map_err(|e| format!("{e:?}"))
    }

    pub fn invalidate_message_presentation(&mut self, channel: Id, message: Id) {
        self.presentation.invalidate(channel, message);
    }
    pub fn message_annotations(
        &self,
        channel: Id,
        message: Id,
        store: &dyn StoreView,
    ) -> Vec<presentation::RenderedAnnotation> {
        if self.presentation.is_empty()
            || self.me.is_none()
            || store.current_user().map(|u| u.id) != self.me
            || store.message(channel, message).is_none()
        {
            return Vec::new();
        }
        self.presentation
            .get(channel, message)
            .filter(|(scope, _)| self.scope_valid(*scope))
            .map(|(scope, a)| presentation::RenderedAnnotation {
                plugin: self.entries[scope.plugin].meta.id,
                annotation: a.clone(),
            })
            .collect()
    }

    /// Layout cache revision changes on activation, settings, account and
    /// scoped state invalidations. No per-message retained plugin state.
    pub fn surface_layout_revision(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.account_generation.hash(&mut hash);
        self.presentation.revision.hash(&mut hash);
        for e in &self.entries {
            if e.active() && e.hook_mask.contains(HookMask::SURFACE) {
                e.meta.id.hash(&mut hash);
                e.generation.hash(&mut hash);
                e.settings_revision.hash(&mut hash);
            }
        }
        hash.finish()
    }

    pub fn has_surface_interest(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.active() && e.hook_mask.contains(HookMask::SURFACE))
    }

    pub fn surface_items(&self, surface: Surface, store: &dyn StoreView) -> Vec<RenderedItem> {
        if self.me.is_none() || !self.has_surface_interest() {
            return Vec::new();
        }
        let target = surface.target();
        if let Surface::GroupMemberRow { channel, user } = surface {
            if store.group_member(channel, user).is_none() {
                return Vec::new();
            }
        }
        if store.current_user().map(|u| u.id) != self.me || !target.visible(store) {
            return Vec::new();
        }
        let mut output = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            if !entry.active() || !entry.hook_mask.contains(HookMask::SURFACE) {
                continue;
            }
            let items = entry.read(HookKind::Surface, self.me, Vec::new(), |p, cx| {
                p.surface_items(cx, surface, store)
            });
            let mut seen = [""; 8];
            let mut count = 0;
            for item in items.into_iter().take(8) {
                if !item.valid() || seen[..count].contains(&item.id()) {
                    continue;
                }
                seen[count] = item.id();
                count += 1;
                let plugin = entry.meta.id;
                let token_for = |command: &str| {
                    let commands = entry.read(HookKind::Menu, self.me, Vec::new(), |p, cx| {
                        p.menu_commands(cx, target)
                    });
                    commands
                        .into_iter()
                        .take(16)
                        .find(|c| {
                            c.id == command
                                && c.valid()
                                && self.granted(index, c.capability)
                                && entry.active()
                        })
                        .map(|command| CommandToken {
                            index,
                            account: self.account_generation,
                            generation: entry.generation,
                            target,
                            command,
                            group: commands::MenuGroup::General,
                        })
                };
                let widget_token = |command: &str, id, kind| {
                    token_for(command)
                        .filter(|t| t.capability() != Capability::LocalPreferenceWrite)
                        .map(|command| surfaces::WidgetToken {
                            command,
                            surface,
                            id,
                            kind,
                            revision: entry.settings_revision,
                        })
                };
                match item {
                    SurfaceItem::StyledLabel { id, text, style } => {
                        output.push(RenderedItem::StyledLabel {
                            plugin,
                            id,
                            text,
                            style,
                        })
                    }
                    SurfaceItem::Label { id, text, tone } => output.push(RenderedItem::Label {
                        plugin,
                        id,
                        text,
                        tone,
                    }),
                    SurfaceItem::Badge { id, text, tooltip } => output.push(RenderedItem::Badge {
                        plugin,
                        id,
                        text,
                        tooltip,
                    }),
                    SurfaceItem::Group { id, label } => {
                        output.push(RenderedItem::Group { plugin, id, label })
                    }
                    SurfaceItem::Separator { id } => {
                        output.push(RenderedItem::Separator { plugin, id })
                    }
                    SurfaceItem::Button { id, command } => {
                        if let Some(token) = token_for(command) {
                            output.push(RenderedItem::Button { plugin, id, token });
                        }
                    }
                    SurfaceItem::Link { id, command } => {
                        if let Some(token) = token_for(command)
                            .filter(|t| t.capability() == Capability::ExternalBrowser)
                        {
                            output.push(RenderedItem::Link { plugin, id, token });
                        }
                    }
                    SurfaceItem::Icon {
                        id,
                        icon,
                        tooltip,
                        command,
                    } => {
                        let token = command.and_then(token_for);
                        if command.is_none() || token.is_some() {
                            output.push(RenderedItem::Icon {
                                plugin,
                                id,
                                icon,
                                tooltip,
                                token,
                            });
                        }
                    }
                    SurfaceItem::Toggle {
                        id,
                        label,
                        checked,
                        command,
                    } => {
                        if let Some(token) = widget_token(
                            command,
                            id,
                            surfaces::InputKind::Toggle { previous: checked },
                        ) {
                            output.push(RenderedItem::Toggle {
                                plugin,
                                id,
                                label,
                                checked,
                                token,
                            });
                        }
                    }
                    SurfaceItem::TextField {
                        id,
                        label,
                        value,
                        max_bytes,
                        command,
                    } => {
                        if let Some(token) =
                            widget_token(command, id, surfaces::InputKind::Text { max_bytes })
                        {
                            output.push(RenderedItem::TextField {
                                plugin,
                                id,
                                label,
                                value,
                                max_bytes,
                                token,
                            });
                        }
                    }
                }
                if output.len() == 16 {
                    return output;
                }
            }
        }
        output
    }

    /// Revalidate widget identity, current schema, account, grant and target
    /// on native user input; a stale widget cannot dispatch a command.
    pub fn run_widget_input(
        &mut self,
        token: surfaces::WidgetToken,
        value: surfaces::WidgetValue,
        store: &dyn StoreView,
    ) -> Result<local_commands::LocalResult, String> {
        use local_commands::LocalResult;
        self.drain_read_faults();
        if !token.valid_value(&value) {
            return Err("Invalid widget input".into());
        }
        let live = self
            .surface_items(token.surface, store)
            .into_iter()
            .any(|item| match item {
                RenderedItem::Toggle { token: t, .. }
                | RenderedItem::TextField { token: t, .. } => t == token,
                _ => false,
            });
        if !live {
            return Err("Widget is no longer available".into());
        }
        let result = self
            .scoped(
                token.command.index,
                CallbackPhase::Command,
                Some(store),
                |p, cx| p.run_widget_input(cx, token.surface, token.command.command.id, &value),
            )
            .ok_or("Widget command failed")?;
        match &result {
            LocalResult::Text(s) if s.len() > 256 || s.chars().any(char::is_control) => {
                Err("Invalid widget result".into())
            }
            LocalResult::Action(a)
                if a.capability() != token.command.capability()
                    || !self.granted(token.command.index, a.capability())
                    || !a.validate() =>
            {
                Err("Unauthorized widget result".into())
            }
            _ => Ok(result),
        }
    }

    pub fn widget_scope_revision(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.account_generation.hash(&mut hash);
        for e in &self.entries {
            if e.active() {
                e.meta.id.hash(&mut hash);
                e.generation.hash(&mut hash);
                e.settings_revision.hash(&mut hash);
            }
        }
        hash.finish()
    }

    pub fn ui_policy(&self, request: UiRequest) -> Option<UiContribution> {
        self.entries
            .iter()
            .filter(|e| e.active() && e.hook_mask.contains(HookMask::UI_POLICY))
            .find_map(|e| {
                e.read(HookKind::UiPolicy, self.me, None, |p, cx| {
                    p.ui_policy(cx, request)
                })
                .filter(|value| request.accepts(value))
            })
    }

    pub fn relative_time(&self, secs: i64) -> String {
        relative_time::relative_time(
            secs,
            matches!(
                self.ui_policy(UiRequest::RelativeTimeRounding),
                Some(UiContribution::FloorRelativeTime)
            ),
        )
    }

    pub fn show_ui(&self, request: UiRequest) -> bool {
        matches!(self.ui_policy(request), Some(UiContribution::Show))
    }

    /// Text for an image the native host is already rendering.
    pub fn image_tooltip(&self, url: &str) -> Option<String> {
        self.entries
            .iter()
            .filter(|e| e.active() && e.hook_mask.contains(HookMask::IMAGE_TOOLTIP))
            .filter_map(|e| {
                e.read(HookKind::ImageTooltip, self.me, None, |p, cx| {
                    p.image_tooltip(cx, url)
                })
            })
            .find(|text| !text.is_empty() && text.len() <= 4096)
    }

    pub fn composer_labels(&self, view: ComposerView<'_>) -> Vec<ComposerLabel> {
        self.entries
            .iter()
            .filter(|e| e.active() && e.hook_mask.contains(HookMask::COMPOSER))
            .filter_map(|e| {
                e.read(HookKind::ComposerLabel, self.me, None, |p, cx| {
                    p.composer_label(cx, view)
                })
            })
            .filter(|label| label.text.len() <= 256)
            .take(8)
            .collect()
    }

    /// Bounded account-specific SDK storage. No filesystem paths are exposed.
    /// Callers must identify their own plugin; this is a trusted-code API.
    pub fn storage_get(&self, index: usize, key: &str) -> Option<&serde_json::Value> {
        let account = self.me?.to_string();
        let entry = self.entries.get(index)?;
        if !entry.enabled || !self.granted(index, Capability::AccountStorage) {
            return None;
        }
        self.account_data
            .get(entry.meta.id)?
            .get(&account)?
            .get(key)
    }

    pub fn storage_set(
        &mut self,
        index: usize,
        key: &str,
        value: Option<serde_json::Value>,
    ) -> Result<(), String> {
        self.storage_write_batch(index, vec![(key.to_owned(), value)])
    }

    fn storage_write_batch(
        &mut self,
        index: usize,
        writes: events::StorageWrites,
    ) -> Result<(), String> {
        self.storage_transaction(index, writes, false)
    }

    fn storage_transaction(
        &mut self,
        index: usize,
        writes: events::StorageWrites,
        clear: bool,
    ) -> Result<(), String> {
        let account = self
            .me
            .ok_or("Account storage requires a signed-in account")?
            .to_string();
        let entry = self.entries.get(index).ok_or("Unknown plugin")?;
        if !entry.enabled || !self.granted(index, Capability::AccountStorage) {
            return Err("Account storage is not granted".into());
        }
        let id = entry.meta.id;
        let mut candidate = self.account_data.get(id).cloned().unwrap_or_default();
        let data = candidate.entry(account.clone()).or_default();
        if clear {
            data.clear();
        }
        for (key, value) in writes {
            if !events::valid_storage_key(&key) {
                return Err("Invalid storage key".into());
            }
            if let Some(value) = value {
                data.insert(key, value);
            } else {
                data.remove(&key);
            }
        }
        if data.len() > 128
            || serde_json::to_vec(data).map_err(|e| e.to_string())?.len() > 64 * 1024
        {
            return Err("Plugin account storage quota exceeded".into());
        }
        if data.is_empty() {
            candidate.remove(&account);
        }
        if candidate.len() > 16 {
            return Err("Plugin account quota exceeded".into());
        }
        self.persist_account_data(id, candidate)
    }

    pub fn has_current_account_data(&self, index: usize) -> bool {
        let Some(me) = self.me else { return false };
        self.entries
            .get(index)
            .and_then(|entry| self.account_data.get(entry.meta.id))
            .is_some_and(|accounts| accounts.contains_key(&me.to_string()))
    }

    /// User-initiated cleanup also works after disable or revocation.
    pub fn clear_current_account_data(&mut self, index: usize) -> Result<(), String> {
        let account = self
            .me
            .ok_or("Account storage requires a signed-in account")?;
        let id = self.entries.get(index).ok_or("Unknown plugin")?.meta.id;
        let Some(mut accounts) = self.account_data.get(id).cloned() else {
            return Ok(());
        };
        if accounts.remove(&account.to_string()).is_none() {
            return Ok(());
        }
        self.persist_account_data(id, accounts)?;
        self.entries[index].generation = self.entries[index].generation.wrapping_add(1);
        self.cancel_stale_tasks();
        Ok(())
    }

    fn persist_account_data(
        &mut self,
        id: &str,
        data: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
    ) -> Result<(), String> {
        let previous = self.account_data.remove(id);
        if !data.is_empty() {
            self.account_data.insert(id.to_owned(), data);
        }
        if let Err(error) = self.try_save() {
            self.account_data.remove(id);
            if let Some(previous) = previous {
                self.account_data.insert(id.to_owned(), previous);
            }
            return Err(error.to_string());
        }
        Ok(())
    }

    /// Invalid writes leave both the current settings and config unchanged.
    /// Persistence failures also restore the in-memory setting.
    pub fn reset_settings(&mut self, index: usize) -> Result<(), String> {
        let mut next = self
            .entries
            .get(index)
            .ok_or("Unknown plugin")?
            .settings
            .clone();
        next.reset_known();
        self.commit_settings(index, next)
    }

    pub fn set_setting(
        &mut self,
        index: usize,
        key: &str,
        value: SettingValue,
    ) -> Result<(), String> {
        self.set_settings(index, [(key, value)])
    }

    pub fn set_settings<'a>(
        &mut self,
        index: usize,
        changes: impl IntoIterator<Item = (&'a str, SettingValue)>,
    ) -> Result<(), String> {
        let mut next = self
            .entries
            .get(index)
            .ok_or("Unknown plugin")?
            .settings
            .clone();
        for (key, value) in changes {
            next.set(key, value).map_err(|e| e.to_string())?;
        }
        self.commit_settings(index, next)
    }

    /// Export only known global settings, not account-scoped values or grants.
    pub fn export_settings_backup(&self, index: usize) -> Result<String, String> {
        let entry = self.entries.get(index).ok_or("Unknown plugin")?;
        let values = entry
            .settings
            .defs()
            .iter()
            .filter(|d| d.scope == SettingScope::Global)
            .map(|d| (d.key.to_owned(), entry.settings.get(d.key)))
            .collect();
        let text = serde_json::to_string_pretty(&backup::SettingsBackup {
            format: 1,
            plugin: entry.meta.id.into(),
            schema: entry.descriptor.schema_version,
            values,
        })
        .map_err(|e| e.to_string())?;
        if text.len() > backup::MAX_BACKUP_BYTES {
            return Err("Settings backup too large".into());
        }
        Ok(text)
    }

    pub fn preview_settings_backup(
        &self,
        index: usize,
        text: &str,
    ) -> Result<backup::BackupPreview, String> {
        if text.len() > backup::MAX_BACKUP_BYTES {
            return Err("Settings backup too large".into());
        }
        let entry = self.entries.get(index).ok_or("Unknown plugin")?;
        let mut data: backup::SettingsBackup =
            serde_json::from_str(text).map_err(|_| "Invalid settings backup")?;
        if data.format != 1
            || data.plugin != entry.meta.id
            || data.schema > entry.descriptor.schema_version
        {
            return Err("Settings backup format, plugin or schema mismatch".into());
        }
        if data.schema < entry.descriptor.schema_version {
            let result = catch_unwind(AssertUnwindSafe(|| {
                entry.plugin.migrate_settings(
                    data.schema,
                    entry.descriptor.schema_version,
                    &mut data.values,
                )
            }));
            if !matches!(result, Ok(Ok(()))) {
                return Err("Settings backup migration failed".into());
            }
        }
        let mut changes = Vec::new();
        for (key, value) in &data.values {
            let def = entry
                .settings
                .defs()
                .iter()
                .find(|d| d.key == key && d.scope == SettingScope::Global)
                .ok_or("Unknown or account-scoped backup key")?;
            def.kind.validate(value).map_err(|e| e.to_string())?;
            let old_value = entry.settings.get(key);
            if old_value != *value {
                changes.push(SettingsChange {
                    key: key.clone(),
                    scope: SettingScope::Global,
                    old_value,
                    new_value: value.clone(),
                });
            }
        }
        Ok(backup::BackupPreview {
            index,
            plugin: entry.meta.id,
            revision: entry.settings_revision,
            account: self.account_generation,
            values: data.values,
            changes,
        })
    }

    pub fn apply_settings_backup(&mut self, preview: backup::BackupPreview) -> Result<(), String> {
        let entry = self.entries.get(preview.index).ok_or("Unknown plugin")?;
        if entry.meta.id != preview.plugin
            || entry.settings_revision != preview.revision
            || self.account_generation != preview.account
        {
            return Err("Settings changed; preview again".into());
        }
        self.set_settings(
            preview.index,
            preview
                .values
                .iter()
                .map(|(key, value)| (key.as_str(), value.clone())),
        )
    }

    fn commit_settings(&mut self, index: usize, next: PluginSettings) -> Result<(), String> {
        self.drain_read_faults();
        let entry = self.entries.get_mut(index).ok_or("Unknown plugin")?;
        if entry.settings.same_values(&next) {
            return Ok(());
        }
        let changes: Vec<_> = next
            .defs()
            .iter()
            .filter_map(|d| {
                let old_value = entry.settings.get(d.key);
                let new_value = next.get(d.key);
                (old_value != new_value).then(|| SettingsChange {
                    key: d.key.into(),
                    scope: d.scope,
                    old_value,
                    new_value,
                })
            })
            .collect();
        let previous = std::mem::replace(&mut entry.settings, next);
        if let Err(error) = self.try_save() {
            self.entries[index].settings = previous;
            return Err(error.to_string());
        }
        let entry = &mut self.entries[index];
        entry.settings_revision = entry.settings_revision.wrapping_add(1);
        let revision = entry.settings_revision;
        let active = entry.active();
        if active {
            entry.runtime_settings = entry.settings.live_snapshot(&entry.runtime_settings);
            entry.restart_pending = entry.settings.defs().iter().any(|d| {
                d.restart_required && entry.settings.get(d.key) != entry.runtime_settings.get(d.key)
            });
        } else {
            entry.runtime_settings = entry.settings.clone();
            entry.restart_pending = false;
        }
        let live_changes: Vec<_> = changes
            .into_iter()
            .filter(|change| {
                !entry
                    .settings
                    .defs()
                    .iter()
                    .any(|d| d.key == change.key && d.restart_required)
            })
            .collect();
        if !live_changes.is_empty() && active {
            self.scoped(index, CallbackPhase::Settings, None, |p, cx| {
                p.on_settings_changed_scoped(cx, revision, &live_changes)
            });
        }
        Ok(())
    }

    fn interested(&mut self, mask: HookMask) -> Vec<usize> {
        self.drain_read_faults();
        if !self
            .entries
            .iter()
            .any(|e| e.active() && e.hook_mask.contains(mask))
        {
            return Vec::new();
        }
        self.active_order()
            .into_iter()
            .filter(|&i| self.entries[i].hook_mask.contains(mask))
            .collect()
    }

    fn invoke<R>(
        &mut self,
        i: usize,
        kind: HookKind,
        f: impl FnOnce(&mut dyn Plugin, &Cx) -> R,
    ) -> Option<R> {
        if !self.entries[i].active() {
            return None;
        }
        let result = self.entries[i].guarded(kind, self.me, None, |p, cx| Some(f(p, cx)));
        if !self.entries[i].active() {
            self.reconcile_dependencies();
            self.cancel_stale_tasks();
        }
        result
    }

    /// Mutations are staged per hook. A panic never commits a partial
    /// change; cancellation never alters the input draft.
    pub fn before_send(&mut self, msg: &mut OutgoingMessage) -> bool {
        let hooks = self.interested(HookMask::SEND);
        if hooks.is_empty() {
            return true;
        }
        let mut working = msg.clone();
        for i in hooks {
            let mut attempt = working.clone();
            match self.invoke(i, HookKind::BeforeSend, |p, cx| {
                p.before_send(cx, &mut attempt)
            }) {
                Some(true) => working = attempt,
                Some(false) => return false,
                None => {}
            }
        }
        *msg = working;
        true
    }

    pub fn prepare_send(&mut self, msg: &mut OutgoingMessage) -> bool {
        if !self.entries.iter().any(|e| {
            e.active()
                && (e.hook_mask.contains(HookMask::SEND) || e.hook_mask.contains(HookMask::DRAFT))
        }) {
            return message_hooks::SendDraft::from_message(msg).valid(msg.uploads.len());
        }
        let mut working = msg.clone();
        if !self.before_send(&mut working) {
            return false;
        }
        // Legacy hooks may change only supported draft fields. Copy no bytes,
        // routing, nonce, captcha, or reply identity from a plugin result.
        let draft = message_hooks::SendDraft::from_message(&working);
        if !draft.valid(msg.uploads.len()) {
            return false;
        }
        working = msg.clone();
        draft.apply(&mut working);
        let context = message_hooks::SendContext {
            channel: msg.channel_id,
            reply: msg.message_reference.as_ref().map(|r| r.message_id),
        };
        let mut draft = message_hooks::SendDraft::from_message(&working);
        for i in self.interested(HookMask::DRAFT) {
            let mut stage = draft.clone();
            match self.invoke(i, HookKind::SendDraft, |p, cx| {
                p.before_send_draft(cx, context, &mut stage)
            }) {
                Some(true) if stage.valid(msg.uploads.len()) => draft = stage,
                Some(true) | Some(false) => return false,
                None => {}
            }
        }
        draft.apply(&mut working);
        *msg = working;
        true
    }

    pub fn prepare_edit(
        &mut self,
        context: message_hooks::EditContext,
        content: &mut String,
    ) -> bool {
        let mut working = content.clone();
        if !self.before_edit(context.channel, &mut working) {
            return false;
        }
        for i in self.interested(HookMask::DRAFT) {
            let mut stage = working.clone();
            match self.invoke(i, HookKind::EditDraft, |p, cx| {
                p.before_edit_draft(cx, context, &mut stage)
            }) {
                Some(true) if stage.len() <= 64 * 1024 => working = stage,
                Some(true) | Some(false) => return false,
                None => {}
            }
        }
        if working.len() > 64 * 1024 {
            return false;
        }
        *content = working;
        true
    }

    pub fn before_edit(&mut self, channel: Id, content: &mut String) -> bool {
        let hooks = self.interested(HookMask::EDIT);
        if hooks.is_empty() {
            return true;
        }
        let mut working = content.clone();
        for i in hooks {
            let mut attempt = working.clone();
            match self.invoke(i, HookKind::BeforeEdit, |p, cx| {
                p.before_edit(cx, channel, &mut attempt)
            }) {
                Some(true) => working = attempt,
                Some(false) => return false,
                None => {}
            }
        }
        *content = working;
        true
    }

    pub fn message_create(&mut self, msg: &mut Message) {
        for i in self.interested(HookMask::CREATE) {
            let mut attempt = msg.clone();
            if self
                .invoke(i, HookKind::MessageCreate, |p, cx| {
                    p.message_create(cx, &mut attempt)
                })
                .is_some()
            {
                *msg = attempt;
            }
        }
    }

    pub fn message_update(&mut self, old: &Message, new: &mut Message) {
        for i in self.interested(HookMask::UPDATE) {
            let mut attempt = new.clone();
            if self
                .invoke(i, HookKind::MessageUpdate, |p, cx| {
                    p.message_update(cx, old, &mut attempt)
                })
                .is_some()
            {
                *new = attempt;
            }
        }
    }

    pub fn message_delete(&mut self, msg: &mut Message) -> DeleteAction {
        let mut action = DeleteAction::Remove;
        for i in self.interested(HookMask::DELETE) {
            let mut attempt = msg.clone();
            if let Some(result) = self.invoke(i, HookKind::MessageDelete, |p, cx| {
                p.message_delete(cx, &mut attempt)
            }) {
                *msg = attempt;
                if result == DeleteAction::Keep {
                    action = DeleteAction::Keep;
                }
            }
        }
        action
    }

    pub fn typing(&mut self, channel: Id) -> bool {
        for i in self.interested(HookMask::TYPING) {
            if self.invoke(i, HookKind::Typing, |p, cx| p.typing(cx, channel)) == Some(false) {
                return false;
            }
        }
        true
    }

    pub fn reply_mention(&mut self, channel: Id, author: Id) -> bool {
        for i in self.interested(HookMask::REPLY) {
            if self.invoke(i, HookKind::Reply, |p, cx| {
                p.reply_mention(cx, channel, author)
            }) == Some(false)
            {
                return false;
            }
        }
        true
    }

    /// Reusable native header contribution; default rendering stays in the host.
    pub fn message_header_names(&self, nick: &str, username: &str) -> (String, Option<String>) {
        for e in self
            .entries
            .iter()
            .filter(|e| e.active() && e.hook_mask.contains(HookMask::HEADER))
        {
            if let Some(value) = e.read(HookKind::Header, self.me, None, |p, cx| {
                p.message_header_names(cx, nick, username)
            }) {
                return value;
            }
        }
        (nick.to_owned(), None)
    }

    pub fn message_actions(&mut self, msg: &Message) -> Vec<(usize, MessageAction)> {
        let mut actions = Vec::new();
        for i in self.interested(HookMask::MESSAGE_MENU) {
            if let Some(list) = self.invoke(i, HookKind::MessageActions, |p, cx| {
                p.message_actions(cx, msg)
            }) {
                let mut ids = BTreeSet::new();
                for action in list
                    .into_iter()
                    .filter(|a| !a.id.is_empty() && a.id.len() <= 64 && a.label.len() <= 256)
                {
                    if actions.len() >= 32 {
                        return actions;
                    }
                    if ids.insert(action.id) {
                        actions.push((i, action));
                    }
                }
            }
        }
        actions
    }

    pub fn run_message_action(
        &mut self,
        index: usize,
        action: &str,
        msg: &mut Message,
    ) -> ActionOutcome {
        self.drain_read_faults();
        if !self
            .entries
            .get(index)
            .is_some_and(|e| e.active() && e.hook_mask.contains(HookMask::MESSAGE_ACTION))
        {
            return ActionOutcome::Nothing;
        }
        if !self
            .invoke(index, HookKind::MessageActions, |p, cx| {
                p.message_actions(cx, msg)
            })
            .is_some_and(|actions| actions.iter().any(|a| a.id == action))
        {
            return ActionOutcome::Nothing;
        }
        let mut attempt = msg.clone();
        let Some(outcome) = self.invoke(index, HookKind::MessageAction, |p, cx| {
            p.run_message_action(cx, action, &mut attempt)
        }) else {
            return ActionOutcome::Nothing;
        };
        if let ActionOutcome::OpenUrl(url) = &outcome {
            if !self.granted(index, Capability::ExternalBrowser)
                || !HostAction::OpenUrl(url.clone()).validate()
            {
                return ActionOutcome::Denied(
                    "Allow external browser access in Rencord settings first.".into(),
                );
            }
        }
        if !matches!(outcome, ActionOutcome::Denied(_)) {
            *msg = attempt;
        }
        outcome
    }
}

fn valid_namespaces<T: Serialize>(namespaces: &BTreeMap<String, BTreeMap<String, T>>) -> bool {
    namespaces.len() <= 16
        && namespaces.iter().all(|(account, values)| {
            account.parse::<u64>().is_ok_and(|id| id > 0)
                && values.len() <= 128
                && values.keys().all(|key| events::valid_storage_key(key))
                && serde_json::to_vec(values).is_ok_and(|bytes| bytes.len() <= 64 * 1024)
        })
}

impl Drop for Rencord {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Same-directory tempfile + atomic replacement; no truncation of the target
/// on write or rename failure. tempfile provides cross-platform replacement.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(bytes)?;
    temp.as_file().sync_all()?;
    temp.persist(path).map_err(|err| err.error)?;
    // The rename is the commit point. A directory fsync failure is reported
    // in logs, not as a rollback after the new file has already replaced it.
    #[cfg(unix)]
    if let Err(error) = std::fs::File::open(parent).and_then(|dir| dir.sync_all()) {
        log::warn!("Could not sync Rencord config directory: {error}");
    }
    Ok(())
}

#[cfg(test)]
mod sdk_foundation_tests {
    use super::*;
    #[test]
    fn registry_contains_26_unique_ids() {
        let r = Rencord::load(None);
        assert_eq!(r.entries().len(), 26);
        assert_eq!(r.by_id.len(), 26);
        for e in r.entries() {
            assert_eq!(r.entry(e.meta.id).unwrap().meta.id, e.meta.id);
        }
        assert!(r.entry("missing").is_none());
    }
    #[test]
    fn config_roundtrip_preserves_unknown_plugins_and_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        std::fs::write(&path, r#"{"plugins":{"SilentTyping":{"enabled":true,"settings":{"future":42,"ignoreChannels":"1,2"}},"FuturePlugin":{"enabled":true,"settings":{"x":"kept"}}}}"#).unwrap();
        let mut r = Rencord::load(Some(path.clone()));
        let i = r.by_id["SilentTyping"];
        r.set_setting(i, "ignoreChannels", SettingValue::Text("3,4".into()))
            .unwrap();
        let reloaded = Rencord::load(Some(path.clone()));
        assert_eq!(
            reloaded
                .entry("SilentTyping")
                .unwrap()
                .settings
                .text("ignoreChannels"),
            "3,4"
        );
        assert_eq!(
            reloaded.entry("SilentTyping").unwrap().settings.values()["future"],
            SettingValue::Number(42.0)
        );
        let file: ConfigFile = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            file.plugins["FuturePlugin"].settings["x"],
            SettingValue::Text("kept".into())
        );
    }
    #[test]
    fn corrupted_file_is_preserved_and_changes_rolled_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        std::fs::write(&path, b"{ broken").unwrap();
        let mut r = Rencord::load(Some(path.clone()));
        assert!(r.config_error().is_some());
        let i = r.by_id["SilentTyping"];
        assert!(r
            .set_setting(i, "ignoreChannels", SettingValue::Text("1".into()))
            .is_err());
        assert_eq!(
            r.entry("SilentTyping")
                .unwrap()
                .settings
                .text("ignoreChannels"),
            ""
        );
        assert!(r.try_save().is_err());
        assert_eq!(std::fs::read(path).unwrap(), b"{ broken");
    }
    #[test]
    fn failed_atomic_replace_does_not_remove_target_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("target");
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("keep"), b"old").unwrap();
        assert!(write_atomic(&path, b"new").is_err());
        assert_eq!(std::fs::read(path.join("keep")).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
    #[test]
    fn invalid_setting_does_not_write_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        let mut r = Rencord::load(Some(path.clone()));
        let i = r.by_id["SilentTyping"];
        assert!(r
            .set_setting(i, "ignoreChannels", SettingValue::Bool(true))
            .is_err());
        assert!(!path.exists());
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct Probe {
        events: Arc<Mutex<Vec<(&'static str, Option<Id>)>>>,
        panic_start: bool,
        panic_hook: bool,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "Probe",
                name: "Probe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn start(&mut self, cx: &Cx) {
            self.events.lock().unwrap().push(("start", cx.me));
            assert!(!self.panic_start, "test start failure");
        }
        fn stop(&mut self, cx: &Cx) {
            self.events.lock().unwrap().push(("stop", cx.me));
        }
        fn typing(&mut self, _cx: &Cx, _: Id) -> bool {
            assert!(!self.panic_hook, "test hook failure");
            false
        }
    }
    type Events = Arc<Mutex<Vec<(&'static str, Option<Id>)>>>;
    fn fixture(panic_start: bool, panic_hook: bool) -> (Rencord, usize, Events) {
        let mut r = Rencord::load(None);
        let i = r.entries.len();
        let events = Arc::new(Mutex::new(Vec::new()));
        let p = Box::new(Probe {
            events: events.clone(),
            panic_start,
            panic_hook,
        });
        let meta = p.meta();
        r.entries.push(Entry {
            plugin: p,
            meta,
            enabled: false,
            desired_enabled: false,
            descriptor: Descriptor::default(),
            requirements: Requirements::default(),
            capabilities: &[],
            user_commands: &[],
            local_commands: &[],
            shortcuts: &[],
            hook_mask: HookMask::ALL,
            event_mask: EventMask::NONE,
            state: RuntimeState::Disabled,
            settings_revision: 0,
            restart_pending: false,
            settings: PluginSettings::default(),
            runtime_settings: PluginSettings::default(),
            config_extra: BTreeMap::new(),
            grants: BTreeSet::new(),
            generation: 0,
            stats: HookStats::default(),
            metrics: Default::default(),
            last_service_error: None,
            read_fault: AtomicBool::new(false),
            crashed: None,
        });
        r.by_id.insert("Probe", i);
        (r, i, events)
    }
    #[test]
    fn account_transition_restart_and_drop_are_ordered() {
        let (mut r, i, events) = fixture(false, false);
        r.set_enabled(i, true).unwrap();
        r.set_me(Some(Id(1)));
        let generation = r.account_generation();
        r.set_me(Some(Id(1)));
        assert_eq!(r.account_generation(), generation);
        r.set_me(Some(Id(2)));
        assert_ne!(r.account_generation(), generation);
        r.restart(i).unwrap();
        r.set_enabled(i, false).unwrap();
        assert!(r.restart(i).is_err());
        drop(r);
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                ("start", None),
                ("stop", None),
                ("start", Some(Id(1))),
                ("stop", Some(Id(1))),
                ("start", Some(Id(2))),
                ("stop", Some(Id(2))),
                ("start", Some(Id(2))),
                ("stop", Some(Id(2))),
            ]
        );
    }
    #[test]
    fn panicking_start_is_quarantined_and_cleaned_once() {
        let (mut r, i, events) = fixture(true, false);
        assert!(r.set_enabled(i, true).is_err());
        assert!(r.entry("Probe").unwrap().crashed.is_some());
        assert!(r.enabled("Probe").is_none());
        drop(r);
        assert_eq!(
            *events.lock().unwrap(),
            vec![("start", None), ("stop", None)]
        );
    }
    #[test]
    fn panicking_hook_is_quarantined_and_cleaned_once() {
        let (mut r, i, events) = fixture(false, true);
        r.set_enabled(i, true).unwrap();
        assert!(r.typing(Id(10)));
        assert!(r.enabled("Probe").is_none());
        assert!(r.typing(Id(10)));
        drop(r);
        assert_eq!(
            *events.lock().unwrap(),
            vec![("start", None), ("stop", None)]
        );
    }
    #[test]
    fn drop_stops_active_plugin_once() {
        let (mut r, i, events) = fixture(false, false);
        r.set_enabled(i, true).unwrap();
        drop(r);
        assert_eq!(
            *events.lock().unwrap(),
            vec![("start", None), ("stop", None)]
        );
    }
    #[test]
    fn failed_enable_persistence_rolls_back_activation() {
        let (mut r, i, events) = fixture(false, false);
        let dir = tempfile::tempdir().unwrap();
        r.path = Some(dir.path().to_owned());
        assert!(r.set_enabled(i, true).is_err());
        assert!(r.enabled("Probe").is_none());
        assert_eq!(
            *events.lock().unwrap(),
            vec![("start", None), ("stop", None)]
        );
    }
}

#[cfg(test)]
mod extension_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    use std::sync::{Arc, Mutex};
    type Log = Arc<Mutex<Vec<(&'static str, &'static str)>>>;
    type Delivered = Arc<Mutex<Vec<(u64, u64, Event)>>>;
    struct Custom {
        id: &'static str,
        deps: &'static [&'static str],
        conflicts: &'static [&'static str],
        log: Log,
        delivered: Delivered,
        panic_event: bool,
    }
    impl Plugin for Custom {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: self.id,
                name: self.id,
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn requirements(&self) -> Requirements {
            Requirements {
                required: self.deps,
                conflicts: self.conflicts,
            }
        }
        fn event_mask(&self) -> EventMask {
            EventMask::SELECTION.union(EventMask::MESSAGE_CREATED)
        }
        fn start(&mut self, _: &Cx) {
            self.log.lock().unwrap().push((self.id, "start"));
        }
        fn stop(&mut self, _: &Cx) {
            self.log.lock().unwrap().push((self.id, "stop"));
        }
        fn on_event(&mut self, cx: &EventContext<'_>, event: Event) {
            assert!(cx.store.is_some());
            assert!(!self.panic_event, "synthetic failure");
            self.delivered
                .lock()
                .unwrap()
                .push((cx.account_generation, cx.sequence, event));
        }
    }
    struct View {
        user: Id,
        channel: Option<Id>,
    }
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.user,
                username: "demo",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            self.channel
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (self.channel == Some(id)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, channel: Id, id: Id) -> Option<MessageView<'_>> {
            self.channel(channel)?;
            (id == Id(9)).then_some(MessageView {
                id,
                channel,
                author: self.user,
                content: "demo",
            })
        }
    }
    fn plugin(
        id: &'static str,
        deps: &'static [&'static str],
        conflicts: &'static [&'static str],
        log: &Log,
        delivered: &Delivered,
        panic_event: bool,
    ) -> Box<dyn Plugin> {
        Box::new(Custom {
            id,
            deps,
            conflicts,
            log: log.clone(),
            delivered: delivered.clone(),
            panic_event,
        })
    }
    #[test]
    fn dependencies_require_explicit_enable_and_block_invalid_disable() {
        let log = Log::default();
        let delivered = Delivered::default();
        let mut r = Rencord::load_with(
            None,
            vec![
                plugin("A", &["B"], &[], &log, &delivered, false),
                plugin("B", &[], &[], &log, &delivered, false),
                plugin("C", &[], &["A"], &log, &delivered, false),
            ],
        );
        assert!(r.set_enabled(0, true).unwrap_err().contains("B"));
        r.set_enabled(1, true).unwrap();
        r.set_enabled(0, true).unwrap();
        assert!(r.set_enabled(2, true).is_err());
        assert!(r.set_enabled(1, false).is_err());
        r.shutdown();
        assert_eq!(
            *log.lock().unwrap(),
            [("B", "start"), ("A", "start"), ("A", "stop"), ("B", "stop")]
        );
    }
    #[test]
    fn events_require_current_authorized_store_and_respect_enablement() {
        let log = Log::default();
        let delivered = Delivered::default();
        let mut r = Rencord::load_with(None, vec![plugin("A", &[], &[], &log, &delivered, false)]);
        let view = View {
            user: Id(1),
            channel: Some(Id(5)),
        };
        r.set_me(Some(Id(1)));
        r.dispatch_selection(&view); // no listeners
        r.set_enabled(0, true).unwrap();
        let other = View {
            user: Id(2),
            channel: Some(Id(6)),
        };
        r.dispatch_selection(&other);
        r.dispatch(
            Event::MessageCreated {
                channel: Id(5),
                message: Id(10),
            },
            Some(&view),
        );
        r.dispatch(
            Event::MessageCreated {
                channel: Id(5),
                message: Id(9),
            },
            None,
        );
        assert!(delivered.lock().unwrap().is_empty());
        let next = View {
            user: Id(1),
            channel: Some(Id(6)),
        };
        r.dispatch_selection(&next);
        r.dispatch_selection(&next); // duplicate
        r.dispatch(
            Event::MessageCreated {
                channel: Id(6),
                message: Id(9),
            },
            Some(&next),
        );
        let events = delivered.lock().unwrap();
        assert_eq!(events.len(), 2);
        assert!(events[0].1 < events[1].1);
        assert_eq!(events[0].0, r.account_generation());
        assert_eq!(
            events[0].2,
            Event::SelectionChanged {
                guild: None,
                channel: Some(Id(6))
            }
        );
        drop(events);
        r.set_enabled(0, false).unwrap();
        r.dispatch_selection(&view);
        assert_eq!(delivered.lock().unwrap().len(), 2);
    }
    #[test]
    fn failed_dependency_event_stops_dependents_before_next_delivery() {
        let log = Log::default();
        let delivered = Delivered::default();
        let mut r = Rencord::load_with(
            None,
            vec![
                plugin("B", &[], &[], &log, &delivered, true),
                plugin("A", &["B"], &[], &log, &delivered, false),
            ],
        );
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        r.set_enabled(1, true).unwrap();
        r.dispatch_selection(&View {
            user: Id(1),
            channel: Some(Id(4)),
        });
        assert!(r.enabled("A").is_none());
        assert!(r.enabled("B").is_none());
        assert!(delivered.lock().unwrap().is_empty());
    }
    #[test]
    fn real_header_provider_uses_same_manager_contract() {
        let mut r = Rencord::load(None);
        let idx = r.by_id["ShowMeYourName"];
        assert_eq!(
            r.message_header_names("Nick", "user"),
            ("Nick".into(), None)
        );
        r.set_enabled(idx, true).unwrap();
        assert_eq!(
            r.message_header_names("Nick", "user"),
            ("user".into(), Some("Nick".into()))
        );
        r.set_setting(idx, "mode", SettingValue::Text("user".into()))
            .unwrap();
        assert_eq!(
            r.message_header_names("Nick", "user"),
            ("user".into(), None)
        );
        r.set_enabled(idx, false).unwrap();
        assert_eq!(
            r.message_header_names("Nick", "user"),
            ("Nick".into(), None)
        );
    }
}

#[cfg(test)]
mod service_tests {
    use super::*;
    use crate::services::{ComposerView, Tone};
    #[test]
    fn character_counter_uses_utf16_selection_limits_and_color_setting() {
        let mut r = Rencord::load(None);
        let index = r.by_id["CharacterCounter"];
        let view = ComposerView {
            text: "a😃",
            selected: Some("😃"),
            limit: 4,
        };
        assert!(r.composer_labels(view).is_empty());
        r.set_enabled(index, true).unwrap();
        let labels = r.composer_labels(view);
        assert_eq!(labels.len(), 1);
        assert_eq!(labels[0].text, "2/3/4");
        assert_eq!(labels[0].tone, Tone::Warning);
        r.set_setting(index, "colorEffects", SettingValue::Bool(false))
            .unwrap();
        assert_eq!(r.composer_labels(view)[0].tone, Tone::Normal);
        assert!(r
            .composer_labels(ComposerView {
                text: "",
                selected: None,
                limit: 2000
            })
            .is_empty());
        r.set_enabled(index, false).unwrap();
        assert!(r.composer_labels(view).is_empty());
    }

    #[test]
    fn copy_command_checks_grant_account_generation_and_activation() {
        let mut r = Rencord::load(None);
        let index = r.by_id["CopyUserURLs"];
        let target = UserTarget {
            user: Id(123),
            guild: None,
        };
        r.set_me(Some(Id(1)));
        r.set_enabled(index, true).unwrap();
        assert!(r.user_commands(target).is_empty());
        assert!(r
            .set_grant(index, Capability::AccountStorage, true)
            .is_err());
        r.set_grant(index, Capability::ClipboardWrite, true)
            .unwrap();
        let (i, account, activation, cmd) = r.user_commands(target).pop().unwrap();
        assert_eq!(i, index);
        assert_eq!(
            r.run_user_command(i, account, activation, cmd.id, target),
            Some(HostAction::CopyText(
                "<https://discord.com/users/123>".into()
            ))
        );
        r.set_grant(index, Capability::ClipboardWrite, false)
            .unwrap();
        assert!(r
            .run_user_command(i, account, activation, cmd.id, target)
            .is_none());
        r.set_grant(index, Capability::ClipboardWrite, true)
            .unwrap();
        r.restart(index).unwrap();
        assert!(r
            .run_user_command(i, account, activation, cmd.id, target)
            .is_none());
        let (_, account2, activation2, _) = r.user_commands(target).pop().unwrap();
        r.set_me(Some(Id(2)));
        assert!(r
            .run_user_command(i, account2, activation2, cmd.id, target)
            .is_none());
    }

    #[test]
    fn external_url_requires_explicit_grant_and_persists_preference() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        let mut r = Rencord::load(Some(path.clone()));
        let index = r.by_id["Translate"];
        r.set_enabled(index, true).unwrap();
        let mut msg = Message {
            content: "test text".into(),
            ..Default::default()
        };
        assert!(matches!(
            r.run_message_action(index, "translate", &mut msg),
            ActionOutcome::Denied(_)
        ));
        r.set_grant(index, Capability::ExternalBrowser, true)
            .unwrap();
        assert!(matches!(
            r.run_message_action(index, "translate", &mut msg),
            ActionOutcome::OpenUrl(_)
        ));
        drop(r);
        let mut r = Rencord::load(Some(path));
        let index = r.by_id["Translate"];
        assert!(r.granted(index, Capability::ExternalBrowser));
        r.set_grant(index, Capability::ExternalBrowser, false)
            .unwrap();
        assert!(matches!(
            r.run_message_action(index, "translate", &mut msg),
            ActionOutcome::Denied(_)
        ));
    }

    #[test]
    fn oversized_storage_batch_keeps_previous_values() {
        let mut r = Rencord::load_with(None, vec![Box::new(StorageProbe)]);
        r.set_enabled(0, true).unwrap();
        r.set_me(Some(Id(1)));
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        r.storage_set(0, "existing", Some(serde_json::json!(7)))
            .unwrap();

        let batch = vec![
            ("existing".into(), Some(serde_json::json!(8))),
            (
                "large".into(),
                Some(serde_json::json!("x".repeat(64 * 1024))),
            ),
        ];
        assert!(r.storage_write_batch(0, batch).is_err());
        assert_eq!(r.storage_get(0, "existing"), Some(&serde_json::json!(7)));
        assert_eq!(r.storage_get(0, "large"), None);
    }

    struct StorageProbe;
    impl Plugin for StorageProbe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "StorageProbe",
                name: "StorageProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::AccountStorage]
        }
    }
    #[test]
    fn account_storage_is_scoped_bounded_and_persistent() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut r = Rencord::load_with(Some(path.clone()), vec![Box::new(StorageProbe)]);
        r.set_enabled(0, true).unwrap();
        r.set_me(Some(Id(1)));
        assert!(r.storage_set(0, "key", Some(serde_json::json!(7))).is_err());
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        assert!(r
            .storage_set(0, "../key", Some(serde_json::json!(7)))
            .is_err());
        r.storage_set(0, "key", Some(serde_json::json!(7))).unwrap();
        assert_eq!(r.storage_get(0, "key"), Some(&serde_json::json!(7)));
        assert!(r
            .storage_set(0, "key", Some(serde_json::json!("x".repeat(65536))))
            .is_err());
        assert_eq!(r.storage_get(0, "key"), Some(&serde_json::json!(7)));
        r.set_me(Some(Id(2)));
        assert!(r.storage_get(0, "key").is_none());
        r.storage_set(0, "key", Some(serde_json::json!(8))).unwrap();
        r.set_me(None);
        assert!(r.storage_get(0, "key").is_none());
        drop(r);
        let mut r = Rencord::load_with(Some(path), vec![Box::new(StorageProbe)]);
        r.set_me(Some(Id(1)));
        assert_eq!(r.storage_get(0, "key"), Some(&serde_json::json!(7)));
        r.set_grant(0, Capability::AccountStorage, false).unwrap();
        assert!(r.storage_get(0, "key").is_none());
        assert!(r.has_current_account_data(0));
        let generation = r.entries[0].generation;
        r.config_read_error = Some("test persistence failure".into());
        assert!(r.clear_current_account_data(0).is_err());
        assert_eq!(r.entries[0].generation, generation);
        assert!(r.has_current_account_data(0));
        r.config_read_error = None;
        r.clear_current_account_data(0).unwrap();
        assert_ne!(r.entries[0].generation, generation);
        assert!(!r.has_current_account_data(0));
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        let path = r.path.clone();
        drop(r);
        let mut r = Rencord::load_with(path, vec![Box::new(StorageProbe)]);
        r.set_me(Some(Id(1)));
        assert!(r.storage_get(0, "key").is_none());
        r.set_me(Some(Id(2)));
        assert_eq!(r.storage_get(0, "key"), Some(&serde_json::json!(8)));
    }
}

#[cfg(test)]
mod managed_service_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    use crate::tasks::{TaskRequest, TaskResult};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    struct View(Id, Id);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.0,
                username: "demo",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            Some(self.1)
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (id == self.1).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
    }

    struct ManagedProbe {
        delivered: Arc<Mutex<Vec<TaskResult>>>,
    }
    impl Plugin for ManagedProbe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "ManagedProbe",
                name: "ManagedProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::AccountStorage]
        }
        fn event_mask(&self) -> EventMask {
            EventMask::SELECTION
        }
        fn on_event(&mut self, cx: &EventContext<'_>, event: Event) {
            if let Event::SelectionChanged {
                channel: Some(ch), ..
            } = event
            {
                // The task receives only copied values, never a borrowed store.
                if cx
                    .storage_set("last_channel", Some(serde_json::json!(ch.0)))
                    .is_ok()
                {
                    cx.spawn(TaskRequest::new(
                        "selection",
                        Duration::from_secs(2),
                        move |cancel| {
                            if cancel.cancelled() {
                                return Err(tasks::TaskError::Cancelled);
                            }
                            Ok(ch.to_string())
                        },
                    ))
                    .unwrap();
                }
            }
        }
        fn on_task_result(&mut self, _: &Cx, result: TaskResult) {
            self.delivered.lock().unwrap().push(result);
        }
    }
    fn fixture() -> (Rencord, Arc<Mutex<Vec<TaskResult>>>) {
        let results = Arc::new(Mutex::new(Vec::new()));
        let mut r = Rencord::load_with(
            None,
            vec![Box::new(ManagedProbe {
                delivered: results.clone(),
            })],
        );
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        (r, results)
    }
    fn drain(r: &mut Rencord) {
        let until = Instant::now() + Duration::from_secs(3);
        while r.poll_tasks() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    #[test]
    fn event_storage_and_background_results_are_scoped() {
        let (mut r, results) = fixture();
        r.dispatch_selection(&View(Id(1), Id(10)));
        assert!(r.storage_get(0, "last_channel").is_none());
        assert_eq!(r.pending_tasks(0), 0);
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        r.dispatch_selection(&View(Id(1), Id(11)));
        assert_eq!(
            r.storage_get(0, "last_channel"),
            Some(&serde_json::json!(11))
        );
        assert_eq!(r.pending_tasks(0), 1);
        drain(&mut r);
        assert_eq!(results.lock().unwrap()[0].result, Ok("11".into()));
        r.dispatch_selection(&View(Id(1), Id(12)));
        r.set_me(Some(Id(2)));
        assert_eq!(r.pending_tasks(0), 0);
        assert!(r.storage_get(0, "last_channel").is_none());
        drain(&mut r);
        assert_eq!(results.lock().unwrap().len(), 1);
        r.dispatch_selection(&View(Id(2), Id(20)));
        assert_eq!(r.pending_tasks(0), 1);
        r.set_grant(0, Capability::AccountStorage, false).unwrap();
        assert_eq!(r.pending_tasks(0), 0);
        drain(&mut r);
        assert_eq!(results.lock().unwrap().len(), 1);
        assert!(r.entries()[0].stats.calls > 0);
    }

    #[test]
    fn disabled_plugin_never_receives_late_task_result() {
        let (mut r, results) = fixture();
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        r.dispatch_selection(&View(Id(1), Id(5)));
        assert_eq!(r.pending_tasks(0), 1);
        r.set_enabled(0, false).unwrap();
        assert_eq!(r.pending_tasks(0), 0);
        drain(&mut r);
        assert!(results.lock().unwrap().is_empty());
    }
}

#[cfg(test)]
mod hook_pipeline_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    struct Probe {
        id: &'static str,
        behavior: u8,
        stopped: Arc<AtomicUsize>,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: self.id,
                name: self.id,
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn hook_mask(&self) -> HookMask {
            if self.behavior == 4 {
                HookMask::NONE
            } else {
                HookMask::SEND.union(HookMask::EDIT).union(HookMask::HEADER)
            }
        }
        fn before_send(&mut self, _: &Cx, msg: &mut OutgoingMessage) -> bool {
            msg.content.push_str(self.id);
            if self.behavior == 1 {
                panic!("test staged send");
            }
            self.behavior != 2
        }
        fn before_edit(&mut self, _: &Cx, _: Id, content: &mut String) -> bool {
            content.push_str(self.id);
            if self.behavior == 1 {
                panic!("test staged edit");
            }
            self.behavior != 2
        }
        fn message_header_names(
            &self,
            _: &Cx,
            _: &str,
            _: &str,
        ) -> Option<(String, Option<String>)> {
            if self.behavior == 3 {
                panic!("test read-only fault");
            }
            None
        }
        fn stop(&mut self, _: &Cx) {
            self.stopped.fetch_add(1, Ordering::Relaxed);
        }
    }
    fn fixture(spec: &[(&'static str, u8)]) -> (Rencord, Arc<AtomicUsize>) {
        let stopped = Arc::new(AtomicUsize::new(0));
        let plugins = spec
            .iter()
            .map(|&(id, behavior)| {
                Box::new(Probe {
                    id,
                    behavior,
                    stopped: stopped.clone(),
                }) as Box<dyn Plugin>
            })
            .collect();
        let mut r = Rencord::load_with(None, plugins);
        for i in 0..spec.len() {
            r.set_enabled(i, true).unwrap();
        }
        (r, stopped)
    }
    #[test]
    fn panicking_send_discards_only_faulty_stage_and_skips_uninterested() {
        let (mut r, stopped) = fixture(&[("A", 0), ("B", 1), ("C", 0), ("D", 4)]);
        let mut msg = OutgoingMessage {
            content: "original".into(),
            ..Default::default()
        };
        assert!(r.before_send(&mut msg));
        assert_eq!(msg.content, "originalAC");
        assert!(r.enabled("B").is_none());
        assert_eq!(stopped.load(Ordering::Relaxed), 1);
    }
    #[test]
    fn cancelled_send_and_edit_preserve_original() {
        let (mut r, _) = fixture(&[("A", 0), ("B", 2), ("C", 0)]);
        let mut msg = OutgoingMessage {
            content: "original".into(),
            ..Default::default()
        };
        assert!(!r.before_send(&mut msg));
        assert_eq!(msg.content, "original");
        let mut content = "original".to_owned();
        assert!(!r.before_edit(Id(1), &mut content));
        assert_eq!(content, "original");
    }
    #[test]
    fn read_only_panic_is_excluded_immediately_and_cleaned_once() {
        let (mut r, stopped) = fixture(&[("A", 3)]);
        let _ = r.message_header_names("nick", "user");
        assert!(r.enabled("A").is_none());
        assert!(!r.poll_tasks());
        assert_eq!(stopped.load(Ordering::Relaxed), 1);
        assert!(r.entries()[0].crashed.is_some());
        assert!(!r.poll_tasks());
        assert_eq!(stopped.load(Ordering::Relaxed), 1);
    }
    #[test]
    fn typed_ui_policies_obey_settings_and_enablement() {
        use crate::services::CountSurface;
        let mut r = Rencord::load(None);
        let count = r.by_id["MemberCount"];
        let timer = r.by_id["CallTimer"];
        let req = UiRequest::MemberCount(CountSurface::MemberList);
        assert!(!r.show_ui(req));
        r.set_enabled(count, true).unwrap();
        assert!(r.show_ui(req));
        r.set_setting(count, "memberList", SettingValue::Bool(false))
            .unwrap();
        assert!(!r.show_ui(req));
        assert!(r.show_ui(UiRequest::MemberCount(CountSurface::GuildTooltip)));
        r.set_enabled(timer, true).unwrap();
        assert_eq!(
            r.ui_policy(UiRequest::VoiceDuration { seconds: 3723 }),
            Some(UiContribution::Text("1:02:03".into()))
        );
        r.set_enabled(timer, false).unwrap();
        assert_eq!(
            r.ui_policy(UiRequest::VoiceDuration { seconds: 3723 }),
            None
        );
    }
}

#[cfg(test)]
mod timer_lifecycle_tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    struct Probe {
        fired: Arc<AtomicUsize>,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "TimerProbe",
                name: "TimerProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn event_mask(&self) -> EventMask {
            EventMask::ACCOUNT
        }
        fn on_event(&mut self, cx: &EventContext<'_>, event: Event) {
            if matches!(event, Event::AccountChanged { signed_in: true }) {
                cx.schedule_timer("tick", Duration::from_millis(100), true)
                    .unwrap();
            }
        }
        fn on_timer(&mut self, _: &Cx, tag: &str) {
            assert_eq!(tag, "tick");
            self.fired.fetch_add(1, Ordering::Relaxed);
        }
    }
    #[test]
    fn timers_follow_activation_and_account_scope() {
        let fired = Arc::new(AtomicUsize::new(0));
        let mut r = Rencord::load_with(
            None,
            vec![Box::new(Probe {
                fired: fired.clone(),
            })],
        );
        r.set_enabled(0, true).unwrap();
        r.set_me(Some(Id(1)));
        assert_eq!(r.pending_timers(0), 1);
        let later = Instant::now() + Duration::from_secs(1);
        assert_eq!(r.poll_services_at(later), Some(Duration::from_millis(100)));
        assert_eq!(fired.load(Ordering::Relaxed), 1);
        assert_eq!(r.poll_services_at(later), Some(Duration::from_millis(100)));
        assert_eq!(fired.load(Ordering::Relaxed), 1);
        r.set_me(None);
        assert_eq!(r.pending_timers(0), 0);
        assert_eq!(r.poll_services_at(later + Duration::from_secs(2)), None);
        r.set_me(Some(Id(2)));
        assert_eq!(r.pending_timers(0), 1);
        r.set_enabled(0, false).unwrap();
        assert_eq!(r.pending_timers(0), 0);
        assert_eq!(fired.load(Ordering::Relaxed), 1);
    }
}

#[cfg(test)]
mod additional_policy_tests {
    use super::*;
    #[test]
    fn relative_rounding_enable_disable_is_reversible() {
        let mut r = Rencord::load(None);
        let i = r.by_id["DontRoundMyTimestamps"];
        let seconds = 365 * 86400 * 7 + 219 * 86400;
        assert_eq!(r.relative_time(-seconds), "8 years ago");
        r.set_enabled(i, true).unwrap();
        assert_eq!(r.relative_time(-seconds), "7 years ago");
        assert_eq!(r.relative_time(seconds), "in 7 years");
        r.set_enabled(i, false).unwrap();
        assert_eq!(r.relative_time(-seconds), "8 years ago");
    }
    #[test]
    fn message_selection_and_link_policy_follow_enablement() {
        let mut r = Rencord::load(None);
        let selection = r.by_id["MessageSelect"];
        let trust = r.by_id["AlwaysTrust"];
        assert_eq!(r.ui_policy(UiRequest::MessageSelection), None);
        assert_eq!(r.ui_policy(UiRequest::ExternalLinkPrompt), None);
        r.set_enabled(selection, true).unwrap();
        assert_eq!(
            r.ui_policy(UiRequest::MessageSelection),
            Some(UiContribution::Selection {
                include_authors: false
            })
        );
        r.set_setting(selection, "authors", SettingValue::Bool(true))
            .unwrap();
        assert_eq!(
            r.ui_policy(UiRequest::MessageSelection),
            Some(UiContribution::Selection {
                include_authors: true
            })
        );
        r.set_enabled(trust, true).unwrap();
        assert_eq!(
            r.ui_policy(UiRequest::ExternalLinkPrompt),
            Some(UiContribution::SkipLinkPrompt)
        );
        r.set_enabled(trust, false).unwrap();
        assert_eq!(r.ui_policy(UiRequest::ExternalLinkPrompt), None);
    }
}

#[cfg(test)]
mod reset_settings_tests {
    use super::*;
    #[test]
    fn reset_restores_defaults_but_preserves_forward_compatible_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        std::fs::write(&path, r#"{"plugins":{"SilentTyping":{"enabled":true,"settings":{"future":42,"ignoreChannels":"1,2"}}}}"#).unwrap();
        let mut r = Rencord::load(Some(path.clone()));
        let i = r.by_id["SilentTyping"];
        r.reset_settings(i).unwrap();
        assert_eq!(
            r.entry("SilentTyping")
                .unwrap()
                .settings
                .text("ignoreChannels"),
            ""
        );
        let reloaded = Rencord::load(Some(path));
        let e = reloaded.entry("SilentTyping").unwrap();
        assert!(e.enabled);
        assert_eq!(
            e.settings.values().get("future"),
            Some(&SettingValue::Number(42.0))
        );
        assert_eq!(e.settings.text("ignoreChannels"), "");
    }
    #[test]
    fn reset_failed_persistence_restores_previous_values() {
        let mut r = Rencord::load(None);
        let i = r.by_id["SilentTyping"];
        r.set_setting(i, "ignoreChannels", SettingValue::Text("123".into()))
            .unwrap();
        let dir = tempfile::tempdir().unwrap();
        r.path = Some(dir.path().to_owned());
        assert!(r.reset_settings(i).is_err());
        assert_eq!(
            r.entry("SilentTyping")
                .unwrap()
                .settings
                .text("ignoreChannels"),
            "123"
        );
    }
}

#[cfg(test)]
mod context_command_tests {
    use super::*;
    use events::{ChannelView, GuildView, MessageView, UserView};
    struct View {
        user: Id,
        visible: bool,
    }
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.user,
                username: "fixture",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            self.visible.then_some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            self.visible.then_some(Id(8))
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (self.visible && id == Id(5)).then_some(ChannelView {
                id,
                guild: Some(Id(8)),
                name: Some("fixture"),
                kind: 0,
            })
        }
        fn guild(&self, id: Id) -> Option<GuildView<'_>> {
            (self.visible && id == Id(8)).then_some(GuildView {
                id,
                name: "fixture",
            })
        }
        fn message(&self, channel: Id, id: Id) -> Option<MessageView<'_>> {
            self.channel(channel)?;
            (id == Id(9)).then_some(MessageView {
                id,
                channel,
                author: self.user,
                content: "fixture",
            })
        }
    }
    struct Probe;
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "ContextProbe",
                name: "ContextProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::LocalNotification]
        }
        fn menu_commands(&self, _: &Cx, _: MenuTarget) -> Vec<MenuCommand> {
            let valid = MenuCommand {
                id: "notice",
                label: "Show notice",
                capability: Capability::LocalNotification,
            };
            vec![
                valid,
                valid,
                MenuCommand {
                    id: "bad id",
                    ..valid
                },
            ]
        }
        fn run_menu_command(&mut self, _: &Cx, _: MenuTarget, _: &str) -> Option<HostAction> {
            Some(HostAction::Notify("Test notice".into()))
        }
    }
    #[test]
    fn commands_are_bound_to_authorized_targets_and_grants() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        let view = View {
            user: Id(1),
            visible: true,
        };
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        let channel = MenuTarget::Channel(Id(5));
        let guild = MenuTarget::Guild(Id(8));
        assert!(r.menu_commands(channel, &view).is_empty());
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        let tokens = r.menu_commands(channel, &view);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].label(), "Show notice");
        assert!(r.run_menu_command(tokens[0], guild, &view).is_none());
        assert!(r
            .run_menu_command(
                tokens[0],
                channel,
                &View {
                    user: Id(1),
                    visible: false
                }
            )
            .is_none());
        assert!(r
            .run_menu_command(
                tokens[0],
                channel,
                &View {
                    user: Id(2),
                    visible: true
                }
            )
            .is_none());
        assert_eq!(
            r.run_menu_command(tokens[0], channel, &view),
            Some(HostAction::Notify("Test notice".into()))
        );
        let msg = MenuTarget::Message {
            channel: Id(5),
            message: Id(9),
        };
        let msg_token = r.menu_commands(msg, &view)[0];
        r.set_grant(0, Capability::LocalNotification, false)
            .unwrap();
        assert!(r.run_menu_command(msg_token, msg, &view).is_none());
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        assert!(r.run_menu_command(msg_token, msg, &view).is_none());
        let token = r.menu_commands(guild, &view)[0];
        r.restart(0).unwrap();
        assert!(r.run_menu_command(token, guild, &view).is_none());
        let token = r.menu_commands(guild, &view)[0];
        r.set_me(Some(Id(2)));
        assert!(r
            .run_menu_command(
                token,
                guild,
                &View {
                    user: Id(2),
                    visible: true
                }
            )
            .is_none());
    }
    #[test]
    fn local_notification_validates_bounded_text() {
        assert!(HostAction::Notify("Notice".into()).validate());
        assert!(!HostAction::Notify(" ".into()).validate());
        assert!(!HostAction::Notify("x".repeat(257)).validate());
        assert!(!HostAction::Notify("a\nb".into()).validate());
    }
}

#[cfg(test)]
mod native_surface_tests {
    use super::*;
    use events::{ChannelView, GuildView, MessageView, UserView};
    use services::Tone;
    struct View(bool);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: Id(1),
                username: "fixture",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            self.0.then_some(Id(2))
        }
        fn selected_guild(&self) -> Option<Id> {
            self.0.then_some(Id(3))
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (self.0 && id == Id(2)).then_some(ChannelView {
                id,
                guild: Some(Id(3)),
                name: Some("fixture"),
                kind: 0,
            })
        }
        fn guild(&self, id: Id) -> Option<GuildView<'_>> {
            (self.0 && id == Id(3)).then_some(GuildView {
                id,
                name: "fixture",
            })
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
    }
    struct Probe;
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "SurfaceProbe",
                name: "SurfaceProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn hook_mask(&self) -> HookMask {
            HookMask::SURFACE
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::LocalNotification]
        }
        fn menu_commands(&self, _: &Cx, _: MenuTarget) -> Vec<MenuCommand> {
            vec![MenuCommand {
                id: "notice",
                label: "Notice",
                capability: Capability::LocalNotification,
            }]
        }
        fn run_menu_command(&mut self, _: &Cx, _: MenuTarget, _: &str) -> Option<HostAction> {
            Some(HostAction::Notify("Notice".into()))
        }
        fn surface_items(&self, _: &Cx, _: Surface, _: &dyn StoreView) -> Vec<SurfaceItem> {
            vec![
                SurfaceItem::Label {
                    id: "label",
                    text: "Ready".into(),
                    tone: Tone::Normal,
                },
                SurfaceItem::Label {
                    id: "label",
                    text: "Duplicate".into(),
                    tone: Tone::Normal,
                },
                SurfaceItem::Label {
                    id: "oversize",
                    text: "x".repeat(257),
                    tone: Tone::Normal,
                },
                SurfaceItem::Button {
                    id: "action",
                    command: "notice",
                },
                SurfaceItem::Button {
                    id: "bad",
                    command: "unknown",
                },
            ]
        }
    }
    #[test]
    fn badge_and_layout_revision_are_bounded_and_lifecycle_scoped() {
        let valid = SurfaceItem::Badge {
            id: "badge",
            text: "Local".into(),
            tooltip: "Fixture".into(),
        };
        assert!(valid.valid());
        assert!(!SurfaceItem::Badge {
            id: "badge",
            text: "x".repeat(65),
            tooltip: "Fixture".into()
        }
        .valid());
        assert!(!SurfaceItem::Badge {
            id: "badge",
            text: "ok".into(),
            tooltip: "bad\n".into()
        }
        .valid());
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        let initial = r.surface_layout_revision();
        r.set_enabled(0, true).unwrap();
        assert_ne!(initial, r.surface_layout_revision());
        let active = r.surface_layout_revision();
        r.set_enabled(0, false).unwrap();
        assert_ne!(active, r.surface_layout_revision());
        assert_eq!(initial, r.surface_layout_revision());
        assert!(r
            .surface_items(
                Surface::MessageHover {
                    channel: Id(2),
                    message: Id(4)
                },
                &View(true)
            )
            .is_empty());
    }
    struct InputProbe;
    impl Plugin for InputProbe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "InputProbe",
                name: "Input probe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn hook_mask(&self) -> HookMask {
            HookMask::SURFACE
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::LocalNotification]
        }
        fn menu_commands(&self, _: &Cx, _: MenuTarget) -> Vec<MenuCommand> {
            vec![MenuCommand {
                id: "input",
                label: "Input",
                capability: Capability::LocalNotification,
            }]
        }
        fn surface_items(&self, _: &Cx, _: Surface, _: &dyn StoreView) -> Vec<SurfaceItem> {
            vec![
                SurfaceItem::Toggle {
                    id: "toggle",
                    label: "Toggle".into(),
                    checked: false,
                    command: "input",
                },
                SurfaceItem::TextField {
                    id: "text",
                    label: "Text".into(),
                    value: "".into(),
                    max_bytes: 8,
                    command: "input",
                },
                SurfaceItem::Link {
                    id: "bad_link",
                    command: "input",
                },
            ]
        }
        fn run_widget_input(
            &mut self,
            _: &ServiceContext<'_>,
            _: Surface,
            _: &str,
            value: &surfaces::WidgetValue,
        ) -> local_commands::LocalResult {
            local_commands::LocalResult::Text(format!("{value:?}"))
        }
    }
    #[test]
    fn widget_inputs_validate_scope_schema_and_capabilities() {
        use surfaces::WidgetValue;
        let mut r = Rencord::load_with(None, vec![Box::new(InputProbe)]);
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        let surface = Surface::ComposerFooter { channel: Id(2) };
        assert!(r.surface_items(surface, &View(true)).is_empty());
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        let items = r.surface_items(surface, &View(true));
        assert_eq!(items.len(), 2);
        let RenderedItem::Toggle { token, .. } = items[0] else {
            panic!("toggle missing")
        };
        let RenderedItem::TextField { token: text, .. } = items[1] else {
            panic!("text missing")
        };
        assert!(r
            .run_widget_input(token, WidgetValue::Toggle(false), &View(true))
            .is_err());
        assert!(r
            .run_widget_input(token, WidgetValue::Text("x".into()), &View(true))
            .is_err());
        assert!(r
            .run_widget_input(text, WidgetValue::Text("123456789".into()), &View(true))
            .is_err());
        assert!(r
            .run_widget_input(text, WidgetValue::Text("x\ny".into()), &View(true))
            .is_err());
        assert!(r
            .run_widget_input(token, WidgetValue::Toggle(true), &View(false))
            .is_err());
        assert!(matches!(
            r.run_widget_input(token, WidgetValue::Toggle(true), &View(true)),
            Ok(local_commands::LocalResult::Text(_))
        ));
        r.set_grant(0, Capability::LocalNotification, false)
            .unwrap();
        assert!(r
            .run_widget_input(text, WidgetValue::Text("x".into()), &View(true))
            .is_err());
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        r.set_me(None);
        r.set_me(Some(Id(1)));
        assert!(r
            .run_widget_input(token, WidgetValue::Toggle(true), &View(true))
            .is_err());
    }
    #[test]
    fn surfaces_are_bounded_authorized_and_use_scoped_commands() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        let surface = Surface::ComposerFooter { channel: Id(2) };
        assert!(r.surface_items(surface, &View(true)).is_empty());
        r.set_enabled(0, true).unwrap();
        assert_eq!(r.surface_items(surface, &View(true)).len(), 1);
        assert!(r.surface_items(surface, &View(false)).is_empty());
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        let items = r.surface_items(surface, &View(true));
        assert_eq!(items.len(), 2);
        let RenderedItem::Button { token, .. } = items[1] else {
            panic!("missing button")
        };
        assert_eq!(
            r.run_menu_command(token, surface.target(), &View(true)),
            Some(HostAction::Notify("Notice".into()))
        );
        assert!(r
            .run_menu_command(token, MenuTarget::Guild(Id(3)), &View(true))
            .is_none());
        r.set_enabled(0, false).unwrap();
        assert!(r.surface_items(surface, &View(true)).is_empty());
        assert!(r
            .run_menu_command(token, surface.target(), &View(true))
            .is_none());
    }
}

#[cfg(test)]
mod phase_a_descriptor_tests {
    use super::*;
    use descriptor::{DependencyVersion, Version, VersionRange};
    use std::sync::{Arc, Mutex};
    type Changes = Arc<Mutex<Vec<(u64, Vec<SettingsChange>)>>>;
    struct Probe {
        id: &'static str,
        desc: Descriptor,
        changes: Changes,
        bad_schema: bool,
        bad_migration: bool,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: self.id,
                name: self.id,
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn descriptor(&self) -> Descriptor {
            self.desc
        }
        fn settings(&self) -> Vec<SettingDef> {
            let mut defs = vec![
                SettingDef::bool("on", "On", "", false),
                SettingDef::number("n", "N", "", 1.0, 0.0, 10.0),
            ];
            if self.bad_schema {
                defs.push(SettingDef::bool("on", "Duplicate", "", false));
            }
            defs
        }
        fn migrate_settings(
            &self,
            from: u32,
            to: u32,
            values: &mut SettingsValues,
        ) -> Result<(), String> {
            if self.bad_migration || from != 0 || to != 1 {
                return Err("fixture migration failed".into());
            }
            if let Some(value) = values.remove("old") {
                values.insert("on".into(), value);
            }
            Ok(())
        }
        fn on_settings_changed(&mut self, _: &Cx, revision: u64, changes: &[SettingsChange]) {
            self.changes
                .lock()
                .unwrap()
                .push((revision, changes.to_vec()));
        }
    }
    fn probe(id: &'static str, desc: Descriptor, changes: &Changes) -> Probe {
        Probe {
            id,
            desc,
            changes: changes.clone(),
            bad_schema: false,
            bad_migration: false,
        }
    }
    #[test]
    fn desired_preference_survives_shutdown_and_quarantine() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut r = Rencord::load(Some(path.clone()));
        let i = r.by_id["SilentTyping"];
        r.set_enabled(i, true).unwrap();
        r.shutdown();
        assert!(!r.entries[i].enabled);
        assert!(r.entries[i].desired_enabled);
        r.try_save().unwrap();
        let mut r = Rencord::load(Some(path.clone()));
        let i = r.by_id["SilentTyping"];
        assert_eq!(r.entries[i].state, RuntimeState::Running);
        r.entries[i].read_fault.store(true, Ordering::Relaxed);
        r.drain_read_faults();
        assert_eq!(r.entries[i].state, RuntimeState::Quarantined);
        assert!(r.entries[i].desired_enabled);
        r.try_save().unwrap();
        let file: ConfigFile = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(file.plugins["SilentTyping"].enabled);
        r.restart(i).unwrap();
        assert_eq!(r.entries[i].state, RuntimeState::Running);
    }
    #[test]
    fn schema_validation_migration_and_future_keys() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(
            &path,
            r#"{"plugins":{"P":{"enabled":true,"settings":{"old":true,"future":7}}}}"#,
        )
        .unwrap();
        let changes = Changes::default();
        let desc = Descriptor {
            schema_version: 1,
            ..Descriptor::default()
        };
        let r = Rencord::load_with(
            Some(path.clone()),
            vec![Box::new(probe("P", desc, &changes))],
        );
        assert!(r.entries[0].settings.bool("on"));
        assert_eq!(
            r.entries[0].settings.values()["future"],
            SettingValue::Number(7.0)
        );
        let file: ConfigFile = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file.plugins["P"].schema_version, 1);
        let bad = Probe {
            bad_schema: true,
            ..probe("Bad", desc, &changes)
        };
        let r = Rencord::load_with(
            None,
            vec![
                Box::new(bad),
                Box::new(probe("P", desc, &changes)),
                Box::new(probe("P", desc, &changes)),
            ],
        );
        assert_eq!(r.entries.len(), 1);
        assert_eq!(r.registration_errors.len(), 2);
        std::fs::write(
            &path,
            r#"{"plugins":{"P":{"enabled":true,"settings":{"old":true}}}}"#,
        )
        .unwrap();
        let before = std::fs::read(&path).unwrap();
        let bad = Probe {
            bad_migration: true,
            ..probe("P", desc, &changes)
        };
        let r = Rencord::load_with(Some(path.clone()), vec![Box::new(bad)]);
        assert!(r.entries.is_empty());
        assert_eq!(r.registration_errors.len(), 1);
        assert_eq!(std::fs::read(path).unwrap(), before);
    }
    #[test]
    fn settings_batch_validates_persists_then_notifies_once() {
        let changes = Changes::default();
        let mut r = Rencord::load_with(
            None,
            vec![Box::new(probe("P", Descriptor::default(), &changes))],
        );
        r.set_enabled(0, true).unwrap();
        assert!(r
            .set_settings(
                0,
                [
                    ("on", SettingValue::Bool(true)),
                    ("n", SettingValue::Number(11.0))
                ]
            )
            .is_err());
        assert!(!r.entries[0].settings.bool("on"));
        assert!(changes.lock().unwrap().is_empty());
        r.set_settings(
            0,
            [
                ("on", SettingValue::Bool(true)),
                ("n", SettingValue::Number(5.0)),
            ],
        )
        .unwrap();
        assert_eq!(changes.lock().unwrap()[0].1.len(), 2);
        assert_eq!(r.entries[0].settings_revision, 1);
        r.set_setting(0, "on", SettingValue::Bool(true)).unwrap();
        assert_eq!(changes.lock().unwrap().len(), 1);
        let dir = tempfile::tempdir().unwrap();
        r.path = Some(dir.path().to_owned());
        assert!(r.reset_settings(0).is_err());
        assert!(r.entries[0].settings.bool("on"));
        assert_eq!(changes.lock().unwrap().len(), 1);
    }
    #[test]
    fn optional_dependencies_do_not_auto_enable_and_versions_are_checked() {
        const RANGE: VersionRange = VersionRange {
            min: Version(1, 0, 0),
            max_exclusive: Version(2, 0, 0),
        };
        const VERSIONS: &[DependencyVersion] = &[DependencyVersion {
            id: "B",
            range: RANGE,
        }];
        let changes = Changes::default();
        let a = Descriptor {
            optional_dependencies: &["B"],
            dependency_versions: VERSIONS,
            ..Descriptor::default()
        };
        let mut r = Rencord::load_with(
            None,
            vec![
                Box::new(probe("A", a, &changes)),
                Box::new(probe("B", Descriptor::default(), &changes)),
            ],
        );
        r.set_enabled(0, true).unwrap();
        assert!(!r.entries[1].enabled);
        assert!(r.set_enabled(1, true).is_err());
        let b = Descriptor {
            version: Version(1, 1, 0),
            ..Descriptor::default()
        };
        let mut r = Rencord::load_with(
            None,
            vec![
                Box::new(probe("A", a, &changes)),
                Box::new(probe("B", b, &changes)),
            ],
        );
        r.set_enabled(0, true).unwrap();
        r.set_enabled(1, true).unwrap();
        assert_eq!(r.active_order(), vec![1, 0]);
        r.set_enabled(1, false).unwrap();
        assert!(r.entries[0].enabled);
    }
}

#[cfg(test)]
mod phase_a_service_tests {
    use super::*;
    use crate::tasks::TaskRequest;
    use std::sync::{Arc, Mutex};
    struct ScopedProbe {
        phases: Arc<Mutex<Vec<CallbackPhase>>>,
        panic_timer: bool,
    }
    impl Plugin for ScopedProbe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "ScopedProbe",
                name: "ScopedProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::AccountStorage, Capability::LocalNotification]
        }
        fn settings(&self) -> Vec<SettingDef> {
            vec![SettingDef::bool("flag", "Flag", "", false)]
        }
        fn on_started(&mut self, cx: &ServiceContext<'_>) {
            self.phases.lock().unwrap().push(cx.phase);
            if cx.me.is_some() {
                cx.schedule_timer("start", Duration::from_millis(50), false)
                    .unwrap();
                cx.storage_set("start", Some(serde_json::json!(1))).unwrap();
                cx.storage_update("start", |v| {
                    Some(serde_json::json!(v.unwrap().as_i64().unwrap() + 1))
                })
                .unwrap();
                assert_eq!(cx.storage_read("start"), Some(serde_json::json!(2)));
                assert_eq!(cx.storage_keys(), vec!["start"]);
                assert!(cx
                    .storage_set_many([
                        ("ok".into(), Some(serde_json::json!(1))),
                        ("bad key".into(), None)
                    ])
                    .is_err());
                assert!(cx.storage_read("ok").is_none());
            }
        }
        fn on_timer_scoped(&mut self, cx: &ServiceContext<'_>, _: &str) {
            self.phases.lock().unwrap().push(cx.phase);
            cx.storage_set("timer", Some(serde_json::json!(true)))
                .unwrap();
            if self.panic_timer {
                panic!("fixture");
            }
            cx.spawn(TaskRequest::new("worker", Duration::from_secs(1), |_| {
                Ok("done".into())
            }))
            .unwrap();
        }
        fn on_task_result_scoped(&mut self, cx: &ServiceContext<'_>, result: TaskResult) {
            self.phases.lock().unwrap().push(cx.phase);
            assert_eq!(result.result, Ok("done".into()));
            cx.storage_set("result", Some(serde_json::json!(true)))
                .unwrap();
        }
        fn on_settings_changed_scoped(
            &mut self,
            cx: &ServiceContext<'_>,
            _: u64,
            _: &[SettingsChange],
        ) {
            self.phases.lock().unwrap().push(cx.phase);
            cx.storage_set("settings", Some(serde_json::json!(true)))
                .unwrap();
        }
        fn user_commands(&self) -> &'static [UserCommand] {
            &[UserCommand {
                id: "local",
                label: "Local",
                capability: Capability::LocalNotification,
            }]
        }
        fn run_user_command_scoped(
            &mut self,
            cx: &ServiceContext<'_>,
            _: &str,
            _: UserTarget,
        ) -> Option<HostAction> {
            self.phases.lock().unwrap().push(cx.phase);
            cx.storage_set("command", Some(serde_json::json!(true)))
                .unwrap();
            Some(HostAction::Notify("ok".into()))
        }
    }
    fn fixture(panic_timer: bool) -> (Rencord, Arc<Mutex<Vec<CallbackPhase>>>) {
        let phases = Arc::new(Mutex::new(Vec::new()));
        let mut r = Rencord::load_with(
            None,
            vec![Box::new(ScopedProbe {
                phases: phases.clone(),
                panic_timer,
            })],
        );
        r.set_grant(0, Capability::AccountStorage, true).unwrap();
        r.set_grant(0, Capability::LocalNotification, true).unwrap();
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        (r, phases)
    }
    #[test]
    fn scoped_start_settings_command_timer_and_task_share_storage() {
        let (mut r, phases) = fixture(false);
        assert_eq!(r.storage_get(0, "start"), Some(&serde_json::json!(2)));
        assert_eq!(r.pending_timers(0), 1);
        r.set_setting(0, "flag", SettingValue::Bool(true)).unwrap();
        let target = UserTarget {
            user: Id(2),
            guild: None,
        };
        let cmd = r.user_commands(target)[0].clone();
        assert_eq!(
            r.run_user_command(cmd.0, cmd.1, cmd.2, cmd.3.id, target),
            Some(HostAction::Notify("ok".into()))
        );
        r.poll_services_at(Instant::now() + Duration::from_millis(100));
        for _ in 0..100 {
            r.poll_tasks();
            if r.storage_get(0, "result").is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        for key in ["timer", "result", "settings", "command"] {
            assert_eq!(r.storage_get(0, key), Some(&serde_json::json!(true)));
        }
        assert_eq!(
            *phases.lock().unwrap(),
            vec![
                CallbackPhase::Started,
                CallbackPhase::Settings,
                CallbackPhase::Command,
                CallbackPhase::Timer,
                CallbackPhase::TaskResult
            ]
        );
        r.set_me(Some(Id(3)));
        assert!(r.storage_get(0, "result").is_none());
        assert_eq!(r.storage_get(0, "start"), Some(&serde_json::json!(2)));
        r.set_enabled(0, false).unwrap();
        assert_eq!(r.pending_timers(0), 0);
        assert_eq!(r.pending_tasks(0), 0);
    }
    #[test]
    fn panicking_scoped_callback_discards_its_staged_effects() {
        let (mut r, _) = fixture(true);
        r.poll_services_at(Instant::now() + Duration::from_millis(100));
        assert_eq!(r.entries[0].state, RuntimeState::Quarantined);
        assert!(r.account_data["ScopedProbe"]["1"].get("timer").is_none());
        assert_eq!(r.pending_tasks(0), 0);
        assert_eq!(r.pending_timers(0), 0);
    }
}

#[cfg(test)]
mod phase_a_account_settings_tests {
    use super::*;
    struct Probe {
        fail_start: bool,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "AccountProbe",
                name: "AccountProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn settings(&self) -> Vec<SettingDef> {
            vec![
                SettingDef::bool("global", "Global", "", false),
                SettingDef::bool("account", "Account", "", false).account(),
                SettingDef::number("number", "Number", "", 1.0, 0.0, 10.0)
                    .visible_when("global", SettingValue::Bool(true))
                    .enabled_when("account", SettingValue::Bool(true))
                    .requires_restart(),
            ]
        }
        fn try_start(&mut self, _: &Cx) -> Result<(), String> {
            if self.fail_start {
                Err("Fixture rejected startup".into())
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn settings_are_account_scoped_persistent_and_conditional() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        let mut r = Rencord::load_with(
            Some(path.clone()),
            vec![Box::new(Probe { fail_start: false })],
        );
        assert!(r
            .set_setting(0, "account", SettingValue::Bool(true))
            .is_err());
        r.set_me(Some(Id(1)));
        r.set_enabled(0, true).unwrap();
        r.set_settings(
            0,
            [
                ("global", SettingValue::Bool(true)),
                ("account", SettingValue::Bool(true)),
            ],
        )
        .unwrap();
        let e = &r.entries[0];
        assert!(e.settings.visible(&e.settings.defs()[2]));
        assert!(e.settings.editable(&e.settings.defs()[2]));
        r.set_setting(0, "number", SettingValue::Number(2.0))
            .unwrap();
        assert!(r.entries[0].restart_pending);
        assert_eq!(r.entries[0].runtime_settings.number("number"), 1.0);
        assert_eq!(r.entries[0].settings.number("number"), 2.0);
        r.restart(0).unwrap();
        assert!(!r.entries[0].restart_pending);
        assert_eq!(r.entries[0].runtime_settings.number("number"), 2.0);
        r.set_me(Some(Id(2)));
        assert!(r.entries[0].settings.bool("global"));
        assert!(!r.entries[0].settings.bool("account"));
        assert!(!r.entries[0]
            .settings
            .editable(&r.entries[0].settings.defs()[2]));
        r.reset_settings(0).unwrap();
        r.set_me(Some(Id(1)));
        assert!(r.entries[0].settings.bool("account"));
        let mut reloaded =
            Rencord::load_with(Some(path), vec![Box::new(Probe { fail_start: false })]);
        reloaded.set_me(Some(Id(1)));
        assert!(reloaded.entries[0].settings.bool("account"));
        reloaded.set_me(Some(Id(2)));
        assert!(!reloaded.entries[0].settings.bool("account"));
    }
    #[test]
    fn global_backup_requires_preview_and_cannot_escalate_or_cross_scope() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe { fail_start: false })]);
        r.set_me(Some(Id(1)));
        r.set_settings(
            0,
            [
                ("global", SettingValue::Bool(true)),
                ("account", SettingValue::Bool(true)),
            ],
        )
        .unwrap();
        let backup = r.export_settings_backup(0).unwrap();
        assert!(!backup.contains("\"account\""));
        assert!(!backup.contains("\"enabled\""));
        r.set_setting(0, "global", SettingValue::Bool(false))
            .unwrap();
        let preview = r.preview_settings_backup(0, &backup).unwrap();
        assert_eq!(preview.changes().len(), 1);
        r.apply_settings_backup(preview.clone()).unwrap();
        assert!(r.entries[0].settings.bool("global"));
        assert!(r.apply_settings_backup(preview).is_err());
        let malicious =
            r#"{"format":1,"plugin":"AccountProbe","schema":0,"values":{"account":false}}"#;
        assert!(r.preview_settings_backup(0, malicious).is_err());
        let malicious = r#"{"format":1,"plugin":"AccountProbe","schema":0,"values":{},"grants":["account_storage"]}"#;
        assert!(r.preview_settings_backup(0, malicious).is_err());
        assert!(r
            .preview_settings_backup(0, &"x".repeat(backup::MAX_BACKUP_BYTES + 1))
            .is_err());
        let preview = r.preview_settings_backup(0, &backup).unwrap();
        r.set_me(Some(Id(2)));
        assert!(r.apply_settings_backup(preview).is_err());
        assert!(!r.entries[0].enabled);
    }
    #[test]
    fn explicit_start_failure_is_not_running_and_does_not_save_enabled() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe { fail_start: true })]);
        assert!(r.set_enabled(0, true).is_err());
        assert_eq!(r.entries[0].state, RuntimeState::Failed);
        assert!(!r.entries[0].desired_enabled);
        assert!(r.enabled("AccountProbe").is_none());
    }
}

#[cfg(test)]
mod phase_a_storage_migration_tests {
    use super::*;
    struct Probe {
        fail: bool,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "StorageProbe",
                name: "StorageProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn descriptor(&self) -> Descriptor {
            Descriptor {
                storage_schema_version: 1,
                ..Descriptor::default()
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::AccountStorage]
        }
        fn migrate_storage(
            &self,
            from: u32,
            to: u32,
            values: &mut events::StorageValues,
        ) -> Result<(), String> {
            if self.fail || from != 0 || to != 1 {
                return Err("fixture migration rejected".into());
            }
            if let Some(value) = values.remove("old") {
                values.insert("new".into(), value);
            }
            Ok(())
        }
        fn on_started(&mut self, cx: &ServiceContext<'_>) {
            if cx.me == Some(Id(1)) {
                assert_eq!(
                    cx.storage_get_many(&["new", "absent"]).unwrap(),
                    vec![Some(serde_json::json!(1)), None]
                );
                cx.storage_clear().unwrap();
                assert!(cx.storage_entries().is_empty());
                cx.storage_set("replacement", Some(serde_json::json!(42)))
                    .unwrap();
            }
        }
    }
    const OLD: &str = r#"{"future_root":{"v":1},"plugins":{"StorageProbe":{"enabled":true,"grants":["account_storage"],"future_plugin":{"v":2},"account_data":{"1":{"old":1},"2":{"old":2}}}}}"#;
    #[test]
    fn storage_schema_migration_and_clear_are_atomic_and_account_scoped() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, OLD).unwrap();
        let mut r = Rencord::load_with(Some(path.clone()), vec![Box::new(Probe { fail: false })]);
        let file: ConfigFile = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file.plugins["StorageProbe"].storage_schema_version, 1);
        assert_eq!(file.extra["future_root"], serde_json::json!({"v":1}));
        assert_eq!(
            file.plugins["StorageProbe"].extra["future_plugin"],
            serde_json::json!({"v":2})
        );
        r.set_me(Some(Id(1)));
        assert_eq!(
            r.storage_get(0, "replacement"),
            Some(&serde_json::json!(42))
        );
        assert!(r.storage_get(0, "new").is_none());
        r.set_me(Some(Id(2)));
        assert_eq!(r.storage_get(0, "new"), Some(&serde_json::json!(2)));
        assert!(r.storage_get(0, "replacement").is_none());
    }
    #[test]
    fn failed_storage_migration_preserves_file_and_unknown_namespace() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, OLD).unwrap();
        let r = Rencord::load_with(Some(path.clone()), vec![Box::new(Probe { fail: true })]);
        assert!(r.entries.is_empty());
        assert_eq!(r.registration_errors.len(), 1);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), OLD);
        assert_eq!(
            r.unknown_plugins["StorageProbe"].account_data["1"]["old"],
            serde_json::json!(1)
        );
    }
}

#[cfg(test)]
mod phase_b_event_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    use std::sync::{Arc, Mutex};
    type Log = Arc<Mutex<Vec<(u64, u64, ConnectionState, Event, bool)>>>;
    struct Probe(Log);
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "EventsProbe",
                name: "EventsProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn event_mask(&self) -> EventMask {
            EventMask::ACCOUNT
                .union(EventMask::CONNECTION)
                .union(EventMask::REFRESH)
                .union(EventMask::HISTORY)
                .union(EventMask::PROFILE)
                .union(EventMask::VOICE)
                .union(EventMask::PERMISSIONS)
        }
        fn on_event(&mut self, cx: &EventContext<'_>, event: Event) {
            self.0.lock().unwrap().push((
                cx.account_generation,
                cx.sequence,
                cx.connection,
                event,
                cx.store.is_some(),
            ));
        }
    }
    struct View(Id);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.0,
                username: "test",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            Some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (id == Id(5)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
        fn collection(
            &self,
            c: crate::query::Collection,
            _: crate::query::PageRequest,
        ) -> Option<crate::query::IdPage> {
            (c == crate::query::Collection::Messages { channel: Id(5) })
                .then_some(crate::query::IdPage::default())
        }
    }
    #[test]
    fn lifecycle_and_history_events_are_scoped_and_ordered() {
        let log = Log::default();
        let mut r = Rencord::load_with(None, vec![Box::new(Probe(log.clone()))]);
        r.set_connection(ConnectionState::Ready);
        assert!(log.lock().unwrap().is_empty());
        r.set_connection(ConnectionState::Connecting);
        r.set_connection(ConnectionState::Connecting);
        r.set_me(Some(Id(1)));
        r.set_connection(ConnectionState::Ready);
        let view = View(Id(1));
        let foreign = View(Id(2));
        r.dispatch(Event::Ready { resumed: false }, Some(&view));
        r.dispatch(Event::Ready { resumed: true }, Some(&foreign));
        r.dispatch(Event::MessageHistoryChanged { channel: Id(5) }, Some(&view));
        r.dispatch(Event::MessageHistoryChanged { channel: Id(6) }, Some(&view));
        r.dispatch(
            Event::ProfileChanged {
                user: Id(2),
                guild: None,
            },
            Some(&view),
        );
        r.dispatch(Event::PermissionsChanged { guild: Id(7) }, Some(&view));
        r.dispatch(
            Event::VoiceConnectionChanged {
                channel: Some(Id(6)),
            },
            Some(&view),
        );
        r.dispatch(Event::AccountChanged { signed_in: false }, Some(&foreign));
        r.set_connection(ConnectionState::Reconnecting);
        r.dispatch(Event::Ready { resumed: true }, Some(&view));
        {
            let l = log.lock().unwrap();
            assert_eq!(l.len(), 6);
            assert_eq!(l[3].3, Event::Ready { resumed: false });
            assert_eq!(l[4].3, Event::MessageHistoryChanged { channel: Id(5) });
            assert!(l.windows(2).all(|w| w[0].1 < w[1].1));
            assert!(l[..3].iter().all(|x| !x.4));
        }
        r.set_me(Some(Id(2)));
        assert_eq!(r.connection_state(), ConnectionState::Offline);
        r.dispatch(Event::StoreRefreshed, Some(&view));
        r.dispatch(Event::StoreRefreshed, Some(&foreign));
        let n = log.lock().unwrap().len();
        assert_eq!(log.lock().unwrap().last().unwrap().3, Event::StoreRefreshed);
        r.set_enabled(0, false).unwrap();
        r.set_connection(ConnectionState::Connecting);
        assert_eq!(log.lock().unwrap().len(), n);
    }
}

#[cfg(test)]
mod phase_b_preference_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    use crate::services::{LocalPreference, PreferenceChange};
    use crate::views::ClientPreferencesView;
    struct Probe;
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "PreferenceProbe",
                name: "PreferenceProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn capabilities(&self) -> &'static [Capability] {
            &[Capability::LocalPreferenceWrite]
        }
        fn menu_commands(&self, _: &Cx, _: MenuTarget) -> Vec<MenuCommand> {
            vec![MenuCommand {
                id: "clock",
                label: "Clock",
                capability: Capability::LocalPreferenceWrite,
            }]
        }
        fn run_menu_command(&mut self, _: &Cx, _: MenuTarget, _: &str) -> Option<HostAction> {
            Some(HostAction::RequestPreference(PreferenceChange {
                key: LocalPreference::Hour24,
                value: true,
            }))
        }
    }
    struct View {
        account: Id,
        visible: bool,
        hour24: bool,
    }
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.account,
                username: "test",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            self.visible.then_some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (self.visible && id == Id(5)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
        fn client_preferences(&self) -> Option<ClientPreferencesView> {
            Some(ClientPreferencesView {
                reduced_motion: false,
                high_contrast: false,
                hour24: self.hour24,
                spellcheck: false,
                desktop_notifications: false,
                streamer_mode: false,
            })
        }
    }
    #[test]
    fn preference_approval_is_scoped_and_rechecks_stale_requests() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        let view = View {
            account: Id(1),
            visible: true,
            hour24: false,
        };
        let target = MenuTarget::Channel(Id(5));
        assert!(r.menu_commands(target, &view).is_empty());
        r.set_grant(0, Capability::LocalPreferenceWrite, true)
            .unwrap();
        let token = r.menu_commands(target, &view)[0];
        let ticket = r.request_preference(token, target, &view).unwrap();
        assert!(!ticket.previous());
        assert_eq!(r.preference_requester(&ticket), Some("PreferenceProbe"));
        assert_eq!(
            r.confirm_preference(ticket, &view),
            Some(PreferenceChange {
                key: LocalPreference::Hour24,
                value: true
            })
        );
        let ticket = r.request_preference(token, target, &view).unwrap();
        assert!(r
            .confirm_preference(
                ticket,
                &View {
                    hour24: true,
                    ..view
                }
            )
            .is_none());
        let ticket = r.request_preference(token, target, &view).unwrap();
        assert!(r
            .confirm_preference(
                ticket,
                &View {
                    visible: false,
                    ..view
                }
            )
            .is_none());
        let ticket = r.request_preference(token, target, &view).unwrap();
        r.set_grant(0, Capability::LocalPreferenceWrite, false)
            .unwrap();
        assert!(r.confirm_preference(ticket, &view).is_none());
        r.set_grant(0, Capability::LocalPreferenceWrite, true)
            .unwrap();
        let token = r.menu_commands(target, &view)[0];
        let ticket = r.request_preference(token, target, &view).unwrap();
        r.set_me(Some(Id(2)));
        assert!(r
            .confirm_preference(
                ticket,
                &View {
                    account: Id(2),
                    ..view
                }
            )
            .is_none());
    }
}

#[cfg(test)]
mod local_command_integration_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    use crate::local_commands::*;
    struct Probe;
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "LocalProbe",
                name: "LocalProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn local_commands(&self) -> &'static [LocalCommand] {
            &[LocalCommand {
                path: "echo say",
                description: "Local echo",
                capability: None,
                args: &[
                    ArgumentSpec {
                        name: "text",
                        kind: ArgumentKind::Text { max_bytes: 20 },
                        required: true,
                        default: None,
                    },
                    ArgumentSpec {
                        name: "count",
                        kind: ArgumentKind::Integer { min: 1, max: 3 },
                        required: false,
                        default: Some("2"),
                    },
                    ArgumentSpec {
                        name: "style",
                        kind: ArgumentKind::Choice(&["short", "long"]),
                        required: false,
                        default: Some("short"),
                    },
                    ArgumentSpec {
                        name: "peer",
                        kind: ArgumentKind::User,
                        required: false,
                        default: None,
                    },
                ],
            }]
        }
        fn run_local_command(
            &mut self,
            cx: &ServiceContext<'_>,
            _: &str,
            args: &Arguments,
        ) -> LocalResult {
            assert_eq!(cx.phase, CallbackPhase::Command);
            let ArgumentValue::Text(text) = &args["text"] else {
                panic!()
            };
            let ArgumentValue::Integer(n) = args["count"] else {
                panic!()
            };
            LocalResult::Text(format!("{text}:{n}"))
        }
    }
    struct View(Id);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: self.0,
                username: "me",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            Some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (id == Id(5)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
        fn user(&self, id: Id) -> Option<UserView<'_>> {
            (id == Id(2)).then_some(UserView {
                id,
                username: "peer",
            })
        }
    }
    #[test]
    fn local_commands_validate_args_defaults_and_account_scope() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        let view = View(Id(1));
        assert_eq!(r.local_suggestions("/rencord", &view).len(), 1);
        assert_eq!(
            r.run_local_command(
                r#"/rencord LocalProbe echo say text="hello world" peer=2"#,
                Id(5),
                &view
            )
            .unwrap(),
            LocalResult::Text("hello world:2".into())
        );
        for bad in [
            "/rencord LocalProbe echo say",
            "/rencord LocalProbe echo say text=x count=4",
            "/rencord LocalProbe echo say text=x text=y",
            "/rencord LocalProbe echo say text=x style=invalid",
            "/rencord LocalProbe echo say text=x peer=3",
            "/rencord Unknown echo say text=x",
        ] {
            assert!(r.run_local_command(bad, Id(5), &view).is_err(), "{bad}");
        }
        assert!(r
            .run_local_command("/rencord LocalProbe echo say text=x", Id(6), &view)
            .is_err());
        assert!(r
            .run_local_command("/rencord LocalProbe echo say text=x", Id(5), &View(Id(2)))
            .is_err());
        r.set_enabled(0, false).unwrap();
        assert!(r.local_suggestions("/rencord", &view).is_empty());
        assert!(r
            .run_local_command("/rencord LocalProbe echo say text=x", Id(5), &view)
            .is_err());
    }
}

#[cfg(test)]
mod typed_draft_tests {
    use super::*;
    use crate::message_hooks::{EditContext, SendContext, SendDraft};
    use discord::model::{MessageReference, Upload, UploadData};
    struct Probe {
        cancel: bool,
    }
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "DraftProbe",
                name: "DraftProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn before_send(&mut self, _: &Cx, msg: &mut OutgoingMessage) -> bool {
            msg.channel_id = Id(999);
            msg.nonce = "changed".into();
            msg.message_reference = None;
            msg.uploads[0].data = UploadData::Memory(std::sync::Arc::from(&b"changed"[..]));
            msg.content.push('!');
            true
        }
        fn before_send_draft(
            &mut self,
            _: &Cx,
            context: SendContext,
            draft: &mut SendDraft,
        ) -> bool {
            assert_eq!(
                context,
                SendContext {
                    channel: Id(5),
                    reply: Some(Id(9))
                }
            );
            draft.upload_names[0] = "renamed.png".into();
            draft.silent = true;
            !self.cancel
        }
        fn before_edit_draft(
            &mut self,
            _: &Cx,
            context: EditContext,
            content: &mut String,
        ) -> bool {
            assert_eq!(
                context,
                EditContext {
                    channel: Id(5),
                    message: Id(9)
                }
            );
            content.push('!');
            !self.cancel
        }
    }
    #[test]
    fn draft_context_cannot_replace_routing_reply_or_upload_bytes() {
        for cancel in [true, false] {
            let mut r = Rencord::load_with(None, vec![Box::new(Probe { cancel })]);
            let mut msg = OutgoingMessage {
                channel_id: Id(5),
                nonce: "original".into(),
                content: "test".into(),
                message_reference: Some(MessageReference {
                    message_id: Id(9),
                    channel_id: Id(5),
                    ..Default::default()
                }),
                uploads: vec![Upload {
                    filename: "photo.png".into(),
                    data: UploadData::Memory(std::sync::Arc::from(&b"original"[..])),
                }],
                ..Default::default()
            };
            assert_eq!(r.prepare_send(&mut msg), !cancel);
            assert_eq!(msg.channel_id, Id(5));
            assert_eq!(msg.nonce, "original");
            assert_eq!(msg.message_reference.unwrap().message_id, Id(9));
            assert_eq!(&*msg.uploads[0].read_all().unwrap(), b"original");
            assert_eq!(msg.content, if cancel { "test" } else { "test!" });
            assert_eq!(
                msg.uploads[0].filename,
                if cancel { "photo.png" } else { "renamed.png" }
            );
            let mut edit = "edit".into();
            assert_eq!(
                r.prepare_edit(
                    EditContext {
                        channel: Id(5),
                        message: Id(9)
                    },
                    &mut edit
                ),
                !cancel
            );
            assert_eq!(edit, if cancel { "edit" } else { "edit!" });
        }
    }
}

#[cfg(test)]
mod annotation_integration_tests {
    use super::*;
    use crate::events::{ChannelView, GuildView, MessageView, UserView};
    struct View(bool);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: Id(1),
                username: "me",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            Some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (id == Id(5)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, ch: Id, id: Id) -> Option<MessageView<'_>> {
            (self.0 && ch == Id(5) && id == Id(9)).then_some(MessageView {
                id,
                channel: ch,
                author: Id(2),
                content: "original",
            })
        }
    }
    struct Probe;
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: "AnnotationProbe",
                name: "AnnotationProbe",
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn event_mask(&self) -> EventMask {
            EventMask::MESSAGE_CREATED
        }
        fn on_event(&mut self, cx: &EventContext<'_>, event: Event) {
            if let Event::MessageCreated { channel, message } = event {
                let a = presentation::Annotation {
                    text: "local note".into(),
                    tone: services::Tone::Muted,
                };
                cx.annotate_message(channel, message, Some(a.clone()))
                    .unwrap();
                assert!(cx.annotate_message(channel, Id(999), Some(a)).is_err());
            }
        }
    }
    #[test]
    fn annotations_require_live_target_and_disappear_on_disable() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe)]);
        r.set_me(Some(Id(1)));
        let view = View(true);
        let event = Event::MessageCreated {
            channel: Id(5),
            message: Id(9),
        };
        r.dispatch(event, Some(&view));
        assert_eq!(r.message_annotations(Id(5), Id(9), &view).len(), 1);
        assert_eq!(view.message(Id(5), Id(9)).unwrap().content, "original");
        assert!(r.message_annotations(Id(5), Id(9), &View(false)).is_empty());
        r.invalidate_message_presentation(Id(5), Id(9));
        assert!(r.message_annotations(Id(5), Id(9), &view).is_empty());
        r.dispatch(event, Some(&view));
        r.set_enabled(0, false).unwrap();
        assert!(r.message_annotations(Id(5), Id(9), &view).is_empty());
    }
}

#[cfg(test)]
mod shortcut_tests {
    use super::*;
    use crate::{
        events::{ChannelView, GuildView, MessageView, UserView},
        local_commands::*,
    };
    struct Probe(&'static str);
    impl Plugin for Probe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: self.0,
                name: self.0,
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: true,
            }
        }
        fn local_commands(&self) -> &'static [LocalCommand] {
            &[LocalCommand {
                path: "show",
                description: "Show fixture",
                args: &[],
                capability: None,
            }]
        }
        fn shortcuts(&self) -> &'static [ShortcutSpec] {
            &[ShortcutSpec {
                function_key: 6,
                path: "show",
            }]
        }
    }
    struct View(bool);
    impl StoreView for View {
        fn current_user(&self) -> Option<UserView<'_>> {
            Some(UserView {
                id: Id(1),
                username: "me",
            })
        }
        fn selected_channel(&self) -> Option<Id> {
            self.0.then_some(Id(5))
        }
        fn selected_guild(&self) -> Option<Id> {
            None
        }
        fn channel(&self, id: Id) -> Option<ChannelView<'_>> {
            (self.0 && id == Id(5)).then_some(ChannelView {
                id,
                guild: None,
                name: None,
                kind: 1,
            })
        }
        fn guild(&self, _: Id) -> Option<GuildView<'_>> {
            None
        }
        fn message(&self, _: Id, _: Id) -> Option<MessageView<'_>> {
            None
        }
    }
    #[test]
    fn conflicts_disable_both_shortcuts_and_visibility_is_required() {
        let mut r = Rencord::load_with(None, vec![Box::new(Probe("One")), Box::new(Probe("Two"))]);
        r.set_me(Some(Id(1)));
        assert!(r.shortcut_command(6, &View(true)).is_none());
        r.set_enabled(1, false).unwrap();
        assert_eq!(
            r.shortcut_command(6, &View(true)).as_deref(),
            Some("/rencord One show")
        );
        assert!(r.shortcut_command(6, &View(false)).is_none());
        assert!(r.shortcut_command(7, &View(true)).is_none());
        r.set_enabled(0, false).unwrap();
        assert!(r.shortcut_command(6, &View(true)).is_none());
    }
}

#[cfg(test)]
mod bulk_start_tests {
    use super::*;
    struct BulkProbe {
        id: &'static str,
        fail: bool,
        required: &'static [&'static str],
    }
    impl Plugin for BulkProbe {
        fn meta(&self) -> PluginMeta {
            PluginMeta {
                id: self.id,
                name: self.id,
                description: "",
                authors: &[],
                vencord_equivalent: None,
                default_enabled: false,
            }
        }
        fn requirements(&self) -> Requirements {
            Requirements {
                required: self.required,
                conflicts: &[],
            }
        }
        fn try_start(&mut self, _: &Cx) -> Result<(), String> {
            if self.fail {
                Err("fixture failure".into())
            } else {
                Ok(())
            }
        }
    }
    #[test]
    fn bulk_start_rolls_back_on_dependency_start_failure() {
        let mut r = Rencord::load_with(
            None,
            vec![
                Box::new(BulkProbe {
                    id: "Base",
                    fail: false,
                    required: &[],
                }),
                Box::new(BulkProbe {
                    id: "Leaf",
                    fail: true,
                    required: &["Base"],
                }),
            ],
        );
        assert!(r.enable_batch(&[1]).is_err());
        assert!(r.enable_batch(&[0, 1]).is_err());
        assert!(!r.entries()[0].enabled);
        assert!(!r.entries()[0].desired_enabled);
        assert!(!r.entries()[1].desired_enabled);
        assert!(r.bulk_tasks.is_none());
    }
    #[test]
    fn bulk_start_commits_dependency_closure_in_order() {
        let mut r = Rencord::load_with(
            None,
            vec![
                Box::new(BulkProbe {
                    id: "Base",
                    fail: false,
                    required: &[],
                }),
                Box::new(BulkProbe {
                    id: "Leaf",
                    fail: false,
                    required: &["Base"],
                }),
            ],
        );
        r.enable_batch(&[1, 0]).unwrap();
        assert!(r.entries().iter().all(|e| e.enabled && e.desired_enabled));
        assert!(r.bulk_tasks.is_none());
        assert!(r.entries()[0]
            .hook_metrics()
            .iter()
            .any(|(kind, s)| *kind == HookKind::Start && s.calls == 1));
        assert!(r.disable_batch(&[0]).is_err());
        assert!(r.entries().iter().all(|e| e.enabled && e.desired_enabled));
        r.disable_batch(&[0, 1]).unwrap();
        assert!(r.entries().iter().all(|e| !e.enabled && !e.desired_enabled));
        assert!(r.entries()[0]
            .hook_metrics()
            .iter()
            .any(|(kind, s)| *kind == HookKind::Stop && s.calls == 1));
    }
}
