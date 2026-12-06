//! # Rencord
//!
//! RustCord's built-in client-mod system: a native take on Vencord.
//!
//! Vencord plugins patch Discord's web bundle and React tree, which a native
//! client doesn't have. Rencord instead exposes typed hooks at the points
//! Vencord plugins usually patch (sending, editing, incoming messages,
//! deletions, typing and message context menus), so Vencord plugins can be
//! ported natively. Settings are declarative and rendered by the client.

pub mod plugins;
pub mod settings;
pub mod theme;

pub use settings::{PluginSettings, SettingDef, SettingError, SettingKind, SettingValue};

use discord::model::{Id, Message, OutgoingMessage};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::io::{self, Write};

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
}

/// A Rencord plugin. Every hook has a no-op default, so a plugin only
/// implements what it needs.
pub trait Plugin: Send {
    fn meta(&self) -> PluginMeta;

    fn settings(&self) -> Vec<SettingDef> {
        Vec::new()
    }

    fn start(&mut self, _cx: &Cx) {}
    fn stop(&mut self, _cx: &Cx) {}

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

pub struct Entry {
    pub plugin: Box<dyn Plugin>,
    pub meta: PluginMeta,
    pub enabled: bool,
    pub settings: PluginSettings,
    /// Set if the plugin panicked; it is disabled until restart.
    pub crashed: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PluginConfig {
    pub enabled: bool,
    #[serde(default)]
    pub settings: BTreeMap<String, SettingValue>,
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
}

pub struct Rencord {
    entries: Vec<Entry>,
    by_id: BTreeMap<&'static str, usize>,
    unknown_plugins: BTreeMap<String, PluginConfig>,
    config_read_error: Option<String>,
    path: Option<PathBuf>,
    me: Option<Id>,
    account_generation: u64,
    pub theme: ThemeConfig,
}

impl Entry {
    fn activate(&mut self, me: Option<Id>) -> Result<(), String> {
        self.enabled = true;
        self.crashed = None;
        self.guarded(me, (), |p, cx| p.start(cx));
        if self.enabled { Ok(()) } else { Err(self.crashed.clone().unwrap_or_else(|| "Plugin failed to start".into())) }
    }

    fn deactivate(&mut self, me: Option<Id>) -> Result<(), String> {
        self.enabled = false;
        let cx = Cx { me, settings: &self.settings };
        if catch_unwind(AssertUnwindSafe(|| self.plugin.stop(&cx))).is_err() {
            log::error!("Rencord plugin {} panicked during cleanup", self.meta.id);
            self.crashed = Some("This plugin crashed during cleanup.".into());
            return Err(self.crashed.clone().unwrap());
        }
        Ok(())
    }

    /// Quarantine a panicking plugin and attempt best-effort cleanup once.
    /// Compiled-in Rust plugins are trusted code; panics are not a sandbox.
    fn guarded<R>(&mut self, me: Option<Id>, fallback: R, f: impl FnOnce(&mut dyn Plugin, &Cx) -> R) -> R {
        let cx = Cx { me, settings: &self.settings };
        match catch_unwind(AssertUnwindSafe(|| f(self.plugin.as_mut(), &cx))) {
            Ok(r) => r,
            Err(_) => {
                log::error!("Rencord plugin {} panicked and was disabled", self.meta.id);
                let cleanup = self.deactivate(me);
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
        for plugin in plugins::builtin() {
            let meta = plugin.meta();
            if by_id.contains_key(meta.id) {
                log::error!("Duplicate Rencord plugin id {}; registration ignored", meta.id);
                continue;
            }
            let saved = file.plugins.remove(meta.id);
            let enabled = saved.as_ref().map(|s| s.enabled).unwrap_or(meta.default_enabled);
            let settings = PluginSettings::new(plugin.settings(), saved.map(|s| s.settings).unwrap_or_default());
            by_id.insert(meta.id, entries.len());
            entries.push(Entry { plugin, meta, enabled, settings, crashed: None });
        }
        let mut r = Self {
            entries, by_id, unknown_plugins: file.plugins, config_read_error,
            path, me: None, account_generation: 0, theme: file.theme,
        };
        let me = r.me;
        for e in r.entries.iter_mut().filter(|e| e.enabled) {
            let _ = e.activate(me);
        }
        r
    }

    pub fn config_error(&self) -> Option<&str> {
        self.config_read_error.as_deref()
    }

    /// Persist the last committed settings without truncating the previous file.
    pub fn try_save(&self) -> io::Result<()> {
        if let Some(error) = &self.config_read_error {
            return Err(io::Error::other(error.clone()));
        }
        let Some(path) = &self.path else { return Ok(()) };
        let mut plugins = self.unknown_plugins.clone();
        for e in &self.entries {
            plugins.insert(e.meta.id.to_string(), PluginConfig {
                enabled: e.enabled,
                settings: e.settings.values().clone(),
            });
        }
        let file = ConfigFile { plugins, theme: self.theme.clone() };
        let json = serde_json::to_vec_pretty(&file).map_err(io::Error::other)?;
        write_atomic(path, &json)
    }

    pub fn save(&self) {
        if let Err(e) = self.try_save() {
            log::error!("couldn't save Rencord config: {e}");
        }
    }

    /// Reinitialize active plugins when identity changes; reconnects for the
    /// same user do not restart them. Old-account cleanup sees the old ID.
    pub fn set_me(&mut self, me: Option<Id>) {
        if self.me == me { return; }
        let old = self.me;
        let active: Vec<usize> = self.entries.iter().enumerate()
            .filter(|(_, e)| e.enabled).map(|(i, _)| i).collect();
        let mut restart = Vec::new();
        for &i in active.iter().rev() {
            if self.entries[i].deactivate(old).is_ok() { restart.push(i); }
        }
        self.me = me;
        self.account_generation = self.account_generation.wrapping_add(1);
        for i in restart.into_iter().rev() {
            let _ = self.entries[i].activate(me);
        }
    }

    pub fn account_generation(&self) -> u64 { self.account_generation }

    /// Stop all active plugins in reverse registration order.
    pub fn shutdown(&mut self) {
        for e in self.entries.iter_mut().rev().filter(|e| e.enabled) {
            let _ = e.deactivate(self.me);
        }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The plugin with this id, if it's enabled (for features the client
    /// implements itself, like MessageSelect).
    pub fn enabled(&self, id: &str) -> Option<&Entry> {
        self.entry(id).filter(|e| e.enabled)
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).and_then(|index| self.entries.get(*index))
    }

    pub fn set_enabled(&mut self, index: usize, enabled: bool) -> Result<(), String> {
        let me = self.me;
        let e = self.entries.get_mut(index).ok_or("Unknown plugin")?;
        if e.enabled == enabled { return Ok(()); }
        if enabled {
            if let Some(error) = &self.config_read_error { return Err(error.clone()); }
            e.activate(me)?;
            if let Err(error) = self.try_save() {
                let _ = self.entries[index].deactivate(me);
                return Err(error.to_string());
            }
        } else {
            let stopped = e.deactivate(me);
            // Do not reactivate a disabled plugin if cleanup or persistence
            // fails; report the error and keep the safer runtime state.
            let saved = self.try_save().map_err(|e| format!("Disabled for this session; could not save: {e}"));
            stopped?;
            saved?;
        }
        Ok(())
    }

    pub fn restart(&mut self, index: usize) -> Result<(), String> {
        let e = self.entries.get_mut(index).ok_or("Unknown plugin")?;
        if !e.enabled { return Err("Enable the plugin before restarting it".into()); }
        e.deactivate(self.me)?;
        e.activate(self.me)
    }

    /// Invalid writes leave both the current settings and config unchanged.
    /// Persistence failures also restore the in-memory setting.
    pub fn set_setting(&mut self, index: usize, key: &str, value: SettingValue) -> Result<(), String> {
        let e = self.entries.get_mut(index).ok_or("Unknown plugin")?;
        if e.settings.values().get(key) == Some(&value) {
            // Validate even an identical value; legacy config can contain invalid values.
            return e.settings.set(key, value).map_err(|e| e.to_string());
        }
        let previous = e.settings.clone();
        e.settings.set(key, value).map_err(|e| e.to_string())?;
        if let Err(error) = self.try_save() {
            self.entries[index].settings = previous;
            return Err(error.to_string());
        }
        Ok(())
    }

    /// Run `f` for every enabled plugin, isolating panics: a crashing plugin
    /// is disabled instead of taking the client down.
    fn each(&mut self, mut f: impl FnMut(&mut dyn Plugin, &Cx) -> bool) -> bool {
        let me = self.me;
        for e in self.entries.iter_mut().filter(|e| e.enabled) {
            if !e.guarded(me, true, &mut f) {
                return false;
            }
        }
        true
    }

    pub fn before_send(&mut self, msg: &mut OutgoingMessage) -> bool {
        self.each(|p, cx| p.before_send(cx, msg))
    }

    pub fn before_edit(&mut self, channel: Id, content: &mut String) -> bool {
        self.each(|p, cx| p.before_edit(cx, channel, content))
    }

    pub fn message_create(&mut self, msg: &mut Message) {
        self.each(|p, cx| {
            p.message_create(cx, msg);
            true
        });
    }

    pub fn message_update(&mut self, old: &Message, new: &mut Message) {
        self.each(|p, cx| {
            p.message_update(cx, old, new);
            true
        });
    }

    /// `Keep` if any plugin wants to keep the message.
    pub fn message_delete(&mut self, msg: &mut Message) -> DeleteAction {
        let mut action = DeleteAction::Remove;
        self.each(|p, cx| {
            if p.message_delete(cx, msg) == DeleteAction::Keep {
                action = DeleteAction::Keep;
            }
            true
        });
        action
    }

    pub fn typing(&mut self, channel: Id) -> bool {
        self.each(|p, cx| p.typing(cx, channel))
    }

    /// Whether a new reply to `author` starts with its ping on.
    pub fn reply_mention(&mut self, channel: Id, author: Id) -> bool {
        self.each(|p, cx| p.reply_mention(cx, channel, author))
    }

    /// (plugin index, action) pairs for a message's context menu.
    pub fn message_actions(&self, msg: &Message) -> Vec<(usize, MessageAction)> {
        let me = self.me;
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.enabled)
            .flat_map(|(i, e)| {
                let cx = Cx { me, settings: &e.settings };
                // (A menu is drawn from `&self`: a plugin that panics here
                // just offers nothing, and is disabled by its next hook.)
                catch_unwind(AssertUnwindSafe(|| e.plugin.message_actions(&cx, msg)))
                    .unwrap_or_default()
                    .into_iter()
                    .map(move |a| (i, a))
            })
            .collect()
    }

    pub fn run_message_action(&mut self, index: usize, action: &str, msg: &mut Message) -> ActionOutcome {
        let me = self.me;
        match self.entries.get_mut(index) {
            Some(e) if e.enabled => e.guarded(me, ActionOutcome::Nothing, |p, cx| p.run_message_action(cx, action, msg)),
            _ => ActionOutcome::Nothing,
        }
    }
}

impl Drop for Rencord {
    fn drop(&mut self) { self.shutdown(); }
}

/// Same-directory tempfile + atomic replacement; no truncation of the target
/// on write or rename failure. tempfile provides cross-platform replacement.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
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
    fn baseline_registry_contains_22_unique_ids() {
        let r = Rencord::load(None);
        assert_eq!(r.entries().len(), 22);
        assert_eq!(r.by_id.len(), 22);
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
        r.set_setting(i, "ignoreChannels", SettingValue::Text("3,4".into())).unwrap();
        let reloaded = Rencord::load(Some(path.clone()));
        assert_eq!(reloaded.entry("SilentTyping").unwrap().settings.text("ignoreChannels"), "3,4");
        assert_eq!(reloaded.entry("SilentTyping").unwrap().settings.values()["future"], SettingValue::Number(42.0));
        let file: ConfigFile = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(file.plugins["FuturePlugin"].settings["x"], SettingValue::Text("kept".into()));
    }
    #[test]
    fn corrupted_file_is_preserved_and_changes_rolled_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rencord.json");
        std::fs::write(&path, b"{ broken").unwrap();
        let mut r = Rencord::load(Some(path.clone()));
        assert!(r.config_error().is_some());
        let i = r.by_id["SilentTyping"];
        assert!(r.set_setting(i, "ignoreChannels", SettingValue::Text("1".into())).is_err());
        assert_eq!(r.entry("SilentTyping").unwrap().settings.text("ignoreChannels"), "");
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
        assert!(r.set_setting(i, "ignoreChannels", SettingValue::Bool(true)).is_err());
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
            PluginMeta { id: "Probe", name: "Probe", description: "", authors: &[],
                vencord_equivalent: None, default_enabled: false }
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
        let p = Box::new(Probe { events: events.clone(), panic_start, panic_hook });
        let meta = p.meta();
        r.entries.push(Entry { plugin: p, meta, enabled: false, settings: PluginSettings::default(), crashed: None });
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
        assert_eq!(*events.lock().unwrap(), vec![
            ("start", None), ("stop", None), ("start", Some(Id(1))),
            ("stop", Some(Id(1))), ("start", Some(Id(2))),
            ("stop", Some(Id(2))), ("start", Some(Id(2))), ("stop", Some(Id(2))),
        ]);
    }
    #[test]
    fn panicking_start_is_quarantined_and_cleaned_once() {
        let (mut r, i, events) = fixture(true, false);
        assert!(r.set_enabled(i, true).is_err());
        assert!(r.entry("Probe").unwrap().crashed.is_some());
        assert!(r.enabled("Probe").is_none());
        drop(r);
        assert_eq!(*events.lock().unwrap(), vec![("start", None), ("stop", None)]);
    }
    #[test]
    fn panicking_hook_is_quarantined_and_cleaned_once() {
        let (mut r, i, events) = fixture(false, true);
        r.set_enabled(i, true).unwrap();
        assert!(r.typing(Id(10)));
        assert!(r.enabled("Probe").is_none());
        assert!(r.typing(Id(10)));
        drop(r);
        assert_eq!(*events.lock().unwrap(), vec![("start", None), ("stop", None)]);
    }
    #[test]
    fn drop_stops_active_plugin_once() {
        let (mut r, i, events) = fixture(false, false);
        r.set_enabled(i, true).unwrap();
        drop(r);
        assert_eq!(*events.lock().unwrap(), vec![("start", None), ("stop", None)]);
    }
    #[test]
    fn failed_enable_persistence_rolls_back_activation() {
        let (mut r, i, events) = fixture(false, false);
        let dir = tempfile::tempdir().unwrap();
        r.path = Some(dir.path().to_owned());
        assert!(r.set_enabled(i, true).is_err());
        assert!(r.enabled("Probe").is_none());
        assert_eq!(*events.lock().unwrap(), vec![("start", None), ("stop", None)]);
    }
}
