//! Declarative plugin settings, rendered generically by the client (the native
//! equivalent of Vencord's `definePluginSettings`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum UTF-8 bytes in a single text setting.
pub const MAX_TEXT_BYTES: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingError {
    UnknownKey,
    WrongType,
    OutOfRange,
    InvalidOption,
    TextTooLong,
    AccountRequired,
    AccountQuota,
    InvalidColor,
    InvalidKeybinding,
}

impl std::fmt::Display for SettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnknownKey => "Unknown setting",
            Self::WrongType => "Incorrect setting type",
            Self::OutOfRange => "Number outside permitted range",
            Self::InvalidOption => "Unknown selection",
            Self::TextTooLong => "Text exceeds the size limit",
            Self::AccountRequired => "Sign in to change account-scoped settings",
            Self::AccountQuota => "Account settings quota exceeded",
            Self::InvalidColor => "Expected a #RRGGBB color",
            Self::InvalidKeybinding => "Expected an allowed key chord, e.g. Ctrl+Shift+K",
        })
    }
}
impl std::error::Error for SettingError {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SettingValue {
    Bool(bool),
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug)]
pub enum SettingKind {
    Bool {
        default: bool,
    },
    Text {
        default: &'static str,
        multiline: bool,
        placeholder: &'static str,
    },
    Number {
        default: f64,
        min: f64,
        max: f64,
    },
    Integer {
        default: i32,
        min: i32,
        max: i32,
    },
    Color {
        default: &'static str,
    },
    Keybinding {
        default: &'static str,
    },
    /// Stored as the option's value string.
    Select {
        default: &'static str,
        options: &'static [(&'static str, &'static str)],
    },
}

impl SettingKind {
    pub fn validate(&self, value: &SettingValue) -> Result<(), SettingError> {
        match (self, value) {
            (Self::Bool { .. }, SettingValue::Bool(_)) => Ok(()),
            (Self::Text { .. }, SettingValue::Text(text)) => {
                if text.len() <= MAX_TEXT_BYTES {
                    Ok(())
                } else {
                    Err(SettingError::TextTooLong)
                }
            }
            (Self::Number { min, max, .. }, SettingValue::Number(n)) => {
                if n.is_finite() && n >= min && n <= max {
                    Ok(())
                } else {
                    Err(SettingError::OutOfRange)
                }
            }
            (Self::Integer { min, max, .. }, SettingValue::Number(n)) => {
                if n.is_finite()
                    && n.fract() == 0.0
                    && *n >= f64::from(*min)
                    && *n <= f64::from(*max)
                {
                    Ok(())
                } else {
                    Err(SettingError::OutOfRange)
                }
            }
            (Self::Color { .. }, SettingValue::Text(text)) => {
                if parse_color(text).is_some() {
                    Ok(())
                } else {
                    Err(SettingError::InvalidColor)
                }
            }
            (Self::Keybinding { .. }, SettingValue::Text(text)) => {
                if valid_keybinding(text) {
                    Ok(())
                } else {
                    Err(SettingError::InvalidKeybinding)
                }
            }
            (Self::Select { options, .. }, SettingValue::Text(text)) => {
                if options.iter().any(|(key, _)| *key == text) {
                    Ok(())
                } else {
                    Err(SettingError::InvalidOption)
                }
            }
            _ => Err(SettingError::WrongType),
        }
    }

    pub fn default_value(&self) -> SettingValue {
        match self {
            SettingKind::Bool { default } => SettingValue::Bool(*default),
            SettingKind::Text { default, .. } => SettingValue::Text(default.to_string()),
            SettingKind::Number { default, .. } => SettingValue::Number(*default),
            SettingKind::Integer { default, .. } => SettingValue::Number(f64::from(*default)),
            SettingKind::Color { default } | SettingKind::Keybinding { default } => {
                SettingValue::Text((*default).into())
            }
            SettingKind::Select { default, .. } => SettingValue::Text(default.to_string()),
        }
    }
}

pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let value = text.strip_prefix('#')?;
    if value.len() != 6 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let n = u32::from_str_radix(value, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

/// Syntax validation only; actual shortcut routing is a later host API.
pub fn valid_keybinding(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    if text.len() > 64 {
        return false;
    }
    let mut parts: Vec<_> = text.split('+').collect();
    let Some(key) = parts.pop() else {
        return false;
    };
    let mut seen = std::collections::BTreeSet::new();
    if !parts
        .into_iter()
        .all(|p| matches!(p, "Ctrl" | "Alt" | "Shift" | "Meta") && seen.insert(p))
    {
        return false;
    }
    let single = key.len() == 1
        && key
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    let function = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n) && key == format!("F{n}"));
    single
        || function
        || matches!(
            key,
            "Enter"
                | "Escape"
                | "Space"
                | "Tab"
                | "Backspace"
                | "Delete"
                | "Up"
                | "Down"
                | "Left"
                | "Right"
                | "Home"
                | "End"
                | "PageUp"
                | "PageDown"
        )
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingScope {
    #[default]
    Global,
    Account,
}

#[derive(Clone, Debug)]
pub struct SettingCondition {
    pub key: &'static str,
    pub equals: SettingValue,
}

#[derive(Clone, Debug)]
pub struct SettingDef {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub kind: SettingKind,
    pub scope: SettingScope,
    pub visible_when: Option<SettingCondition>,
    pub enabled_when: Option<SettingCondition>,
    pub restart_required: bool,
}

impl SettingDef {
    pub fn bool(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: bool,
    ) -> Self {
        Self {
            key,
            label,
            description,
            kind: SettingKind::Bool { default },
            scope: SettingScope::Global,
            visible_when: None,
            enabled_when: None,
            restart_required: false,
        }
    }

    pub fn text(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        placeholder: &'static str,
        multiline: bool,
    ) -> Self {
        Self {
            key,
            label,
            description,
            kind: SettingKind::Text {
                default: "",
                multiline,
                placeholder,
            },
            scope: SettingScope::Global,
            visible_when: None,
            enabled_when: None,
            restart_required: false,
        }
    }

    pub fn number(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: f64,
        min: f64,
        max: f64,
    ) -> Self {
        Self {
            key,
            label,
            description,
            kind: SettingKind::Number { default, min, max },
            scope: SettingScope::Global,
            visible_when: None,
            enabled_when: None,
            restart_required: false,
        }
    }

    pub fn select(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: &'static str,
        options: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            key,
            label,
            description,
            kind: SettingKind::Select { default, options },
            scope: SettingScope::Global,
            visible_when: None,
            enabled_when: None,
            restart_required: false,
        }
    }
    pub fn integer(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: i32,
        min: i32,
        max: i32,
    ) -> Self {
        let mut def = Self::bool(key, label, description, false);
        def.kind = SettingKind::Integer { default, min, max };
        def
    }
    pub fn color(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: &'static str,
    ) -> Self {
        let mut def = Self::bool(key, label, description, false);
        def.kind = SettingKind::Color { default };
        def
    }
    pub fn keybinding(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: &'static str,
    ) -> Self {
        let mut def = Self::bool(key, label, description, false);
        def.kind = SettingKind::Keybinding { default };
        def
    }
    pub fn account(mut self) -> Self {
        self.scope = SettingScope::Account;
        self
    }
    pub fn visible_when(mut self, key: &'static str, equals: SettingValue) -> Self {
        self.visible_when = Some(SettingCondition { key, equals });
        self
    }
    pub fn enabled_when(mut self, key: &'static str, equals: SettingValue) -> Self {
        self.enabled_when = Some(SettingCondition { key, equals });
        self
    }
    pub fn requires_restart(mut self) -> Self {
        self.restart_required = true;
        self
    }
}

/// A plugin's current settings: stored values with fallbacks to the defaults.
#[derive(Clone, Default)]
pub struct PluginSettings {
    defs: Vec<SettingDef>,
    values: BTreeMap<String, SettingValue>,
    account_values: BTreeMap<String, BTreeMap<String, SettingValue>>,
    account: Option<String>,
}

impl std::fmt::Debug for PluginSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginSettings")
            .field("definitions", &self.defs.len())
            .finish_non_exhaustive()
    }
}

impl PluginSettings {
    pub fn new(defs: Vec<SettingDef>, values: BTreeMap<String, SettingValue>) -> Self {
        Self {
            defs,
            values,
            account_values: BTreeMap::new(),
            account: None,
        }
    }

    pub fn defs(&self) -> &[SettingDef] {
        &self.defs
    }

    pub fn values(&self) -> &BTreeMap<String, SettingValue> {
        &self.values
    }

    pub(crate) fn with_accounts(
        mut self,
        values: BTreeMap<String, BTreeMap<String, SettingValue>>,
    ) -> Self {
        self.account_values = values;
        self
    }
    pub(crate) fn account_values(&self) -> &BTreeMap<String, BTreeMap<String, SettingValue>> {
        &self.account_values
    }
    pub(crate) fn set_account(&mut self, account: Option<discord::model::Id>) {
        self.account = account.map(|id| id.to_string());
    }
    /// Build the active snapshot, retaining prior effective values of settings
    /// declared restart-required. Saved values remain independently visible
    /// to the settings UI and persistence layer.
    pub(crate) fn live_snapshot(&self, previous: &Self) -> Self {
        let mut live = self.clone();
        for def in &self.defs {
            if !def.restart_required {
                continue;
            }
            match def.scope {
                SettingScope::Global => {
                    live.values.remove(def.key);
                    if let Some(value) = previous.values.get(def.key) {
                        live.values.insert(def.key.into(), value.clone());
                    }
                }
                SettingScope::Account => {
                    if let Some(account) = self.account.as_ref() {
                        if let Some(values) = live.account_values.get_mut(account) {
                            values.remove(def.key);
                        }
                        if let Some(value) = previous
                            .account_values
                            .get(account)
                            .and_then(|v| v.get(def.key))
                        {
                            live.account_values
                                .entry(account.clone())
                                .or_default()
                                .insert(def.key.into(), value.clone());
                        }
                    }
                }
            }
        }
        live
    }

    pub(crate) fn same_values(&self, other: &Self) -> bool {
        self.values == other.values && self.account_values == other.account_values
    }
    pub fn visible(&self, def: &SettingDef) -> bool {
        def.visible_when
            .as_ref()
            .is_none_or(|c| self.get(c.key) == c.equals)
    }
    pub fn editable(&self, def: &SettingDef) -> bool {
        (def.scope == SettingScope::Global || self.account.is_some())
            && def
                .enabled_when
                .as_ref()
                .is_none_or(|c| self.get(c.key) == c.equals)
    }
    pub fn get(&self, key: &str) -> SettingValue {
        if let Some(def) = self.defs.iter().find(|d| d.key == key) {
            let value = match def.scope {
                SettingScope::Global => self.values.get(key),
                SettingScope::Account => self
                    .account
                    .as_ref()
                    .and_then(|a| self.account_values.get(a))
                    .and_then(|m| m.get(key)),
            };
            if let Some(value) = value {
                if def.kind.validate(value).is_ok() {
                    return value.clone();
                }
            }
            return def.kind.default_value();
        }
        SettingValue::Bool(false)
    }

    pub fn bool(&self, key: &str) -> bool {
        matches!(self.get(key), SettingValue::Bool(true))
    }

    pub fn number(&self, key: &str) -> f64 {
        match self.get(key) {
            SettingValue::Number(n) => n,
            SettingValue::Text(t) => t.parse().unwrap_or(0.0),
            SettingValue::Bool(b) => b as u8 as f64,
        }
    }

    pub fn text(&self, key: &str) -> String {
        match self.get(key) {
            SettingValue::Text(t) => t,
            SettingValue::Number(n) => n.to_string(),
            SettingValue::Bool(b) => b.to_string(),
        }
    }

    /// Comma / whitespace / newline separated list.
    pub fn list(&self, key: &str) -> Vec<String> {
        self.text(key)
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect()
    }

    /// Restore known schema defaults while preserving unknown keys from newer versions.
    pub fn reset_known(&mut self) {
        for def in &self.defs {
            match def.scope {
                SettingScope::Global => {
                    self.values.remove(def.key);
                }
                SettingScope::Account => {
                    if let Some(values) = self
                        .account
                        .as_ref()
                        .and_then(|a| self.account_values.get_mut(a))
                    {
                        values.remove(def.key);
                    }
                }
            }
        }
        self.account_values.retain(|_, values| !values.is_empty());
    }

    pub fn set(&mut self, key: &str, value: SettingValue) -> Result<(), SettingError> {
        let def = self
            .defs
            .iter()
            .find(|d| d.key == key)
            .ok_or(SettingError::UnknownKey)?;
        def.kind.validate(&value)?;
        match def.scope {
            SettingScope::Global => {
                self.values.insert(key.to_string(), value);
            }
            SettingScope::Account => {
                let account = self.account.clone().ok_or(SettingError::AccountRequired)?;
                if !self.account_values.contains_key(&account) && self.account_values.len() >= 16 {
                    return Err(SettingError::AccountQuota);
                }
                let mut values = self
                    .account_values
                    .get(&account)
                    .cloned()
                    .unwrap_or_default();
                values.insert(key.into(), value);
                if values.len() > 128
                    || serde_json::to_vec(&values).map_or(true, |v| v.len() > 64 * 1024)
                {
                    return Err(SettingError::AccountQuota);
                }
                self.account_values.insert(account, values);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    fn settings() -> PluginSettings {
        PluginSettings::new(
            vec![
                SettingDef::bool("on", "On", "", true),
                SettingDef::number("n", "N", "", 2.0, 0.0, 10.0),
                SettingDef::select("choice", "Choice", "", "a", &[("a", "A"), ("b", "B")]),
                SettingDef::text("text", "Text", "", "", false),
            ],
            BTreeMap::new(),
        )
    }
    #[test]
    fn invalid_updates_do_not_change_values() {
        let mut s = settings();
        assert_eq!(
            s.set("on", SettingValue::Text("false".into())),
            Err(SettingError::WrongType)
        );
        assert!(s.bool("on"));
        assert_eq!(
            s.set("n", SettingValue::Number(f64::NAN)),
            Err(SettingError::OutOfRange)
        );
        assert_eq!(
            s.set("n", SettingValue::Number(11.0)),
            Err(SettingError::OutOfRange)
        );
        assert_eq!(
            s.set("choice", SettingValue::Text("c".into())),
            Err(SettingError::InvalidOption)
        );
        assert_eq!(
            s.set("text", SettingValue::Text("x".repeat(MAX_TEXT_BYTES + 1))),
            Err(SettingError::TextTooLong)
        );
        assert_eq!(
            s.set("unknown", SettingValue::Bool(false)),
            Err(SettingError::UnknownKey)
        );
        assert!(s.values().is_empty());
    }
    #[test]
    fn valid_updates_accept_boundaries_and_choices() {
        let mut s = settings();
        s.set("n", SettingValue::Number(10.0)).unwrap();
        s.set("choice", SettingValue::Text("b".into())).unwrap();
        assert_eq!(s.number("n"), 10.0);
        assert_eq!(s.text("choice"), "b");
    }
    #[test]
    fn invalid_saved_data_falls_back_without_erasing_it() {
        let mut s = settings();
        s.values
            .insert("n".into(), SettingValue::Text("bad".into()));
        s.values.insert("future".into(), SettingValue::Bool(true));
        assert_eq!(s.number("n"), 2.0);
        assert_eq!(s.values().get("future"), Some(&SettingValue::Bool(true)));
        assert_eq!(s.get("future"), SettingValue::Bool(false));
        assert_eq!(s.values().get("n"), Some(&SettingValue::Text("bad".into())));
    }
}

#[cfg(test)]
mod typed_settings_tests {
    use super::*;
    #[test]
    fn integer_color_and_keybinding_are_validated() {
        let mut s = PluginSettings::new(
            vec![
                SettingDef::integer("n", "N", "", 1, 0, 10),
                SettingDef::color("color", "Color", "", "#123456"),
                SettingDef::keybinding("key", "Shortcut", "", "Ctrl+Shift+K"),
            ],
            BTreeMap::new(),
        );
        assert!(s.set("n", SettingValue::Number(1.5)).is_err());
        assert!(s.set("n", SettingValue::Number(10.0)).is_ok());
        assert_eq!(parse_color(&s.text("color")), Some([0x12, 0x34, 0x56]));
        assert!(s
            .set("color", SettingValue::Text("#gg0000".into()))
            .is_err());
        assert!(s.set("color", SettingValue::Text("#FFFFFF".into())).is_ok());
        for key in [
            "Ctrl+Ctrl+K",
            "Ctrl+foo",
            "Ctrl+F99",
            "Ctrl+F01",
            "Ctrl+",
            "a",
        ] {
            assert!(!valid_keybinding(key), "{key}");
        }
        for key in ["", "Ctrl+Shift+K", "Alt+F12", "Escape"] {
            assert!(valid_keybinding(key), "{key}");
        }
    }
}
