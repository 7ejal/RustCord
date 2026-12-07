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
}

impl std::fmt::Display for SettingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::UnknownKey => "Unknown setting",
            Self::WrongType => "Incorrect setting type",
            Self::OutOfRange => "Number outside permitted range",
            Self::InvalidOption => "Unknown selection",
            Self::TextTooLong => "Text exceeds the size limit",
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
                if text.len() <= MAX_TEXT_BYTES { Ok(()) } else { Err(SettingError::TextTooLong) }
            }
            (Self::Number { min, max, .. }, SettingValue::Number(n)) => {
                if n.is_finite() && n >= min && n <= max { Ok(()) } else { Err(SettingError::OutOfRange) }
            }
            (Self::Select { options, .. }, SettingValue::Text(text)) => {
                if options.iter().any(|(key, _)| *key == text) { Ok(()) } else { Err(SettingError::InvalidOption) }
            }
            _ => Err(SettingError::WrongType),
        }
    }

    pub fn default_value(&self) -> SettingValue {
        match self {
            SettingKind::Bool { default } => SettingValue::Bool(*default),
            SettingKind::Text { default, .. } => SettingValue::Text(default.to_string()),
            SettingKind::Number { default, .. } => SettingValue::Number(*default),
            SettingKind::Select { default, .. } => SettingValue::Text(default.to_string()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SettingDef {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub kind: SettingKind,
}

impl SettingDef {
    pub fn bool(key: &'static str, label: &'static str, description: &'static str, default: bool) -> Self {
        Self { key, label, description, kind: SettingKind::Bool { default } }
    }

    pub fn text(key: &'static str, label: &'static str, description: &'static str, placeholder: &'static str, multiline: bool) -> Self {
        Self {
            key,
            label,
            description,
            kind: SettingKind::Text { default: "", multiline, placeholder },
        }
    }

    pub fn number(key: &'static str, label: &'static str, description: &'static str, default: f64, min: f64, max: f64) -> Self {
        Self { key, label, description, kind: SettingKind::Number { default, min, max } }
    }

    pub fn select(
        key: &'static str,
        label: &'static str,
        description: &'static str,
        default: &'static str,
        options: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self { key, label, description, kind: SettingKind::Select { default, options } }
    }
}

/// A plugin's current settings: stored values with fallbacks to the defaults.
#[derive(Clone, Debug, Default)]
pub struct PluginSettings {
    defs: Vec<SettingDef>,
    values: BTreeMap<String, SettingValue>,
}

impl PluginSettings {
    pub fn new(defs: Vec<SettingDef>, values: BTreeMap<String, SettingValue>) -> Self {
        Self { defs, values }
    }

    pub fn defs(&self) -> &[SettingDef] {
        &self.defs
    }

    pub fn values(&self) -> &BTreeMap<String, SettingValue> {
        &self.values
    }

    pub fn get(&self, key: &str) -> SettingValue {
        if let Some(def) = self.defs.iter().find(|d| d.key == key) {
            if let Some(value) = self.values.get(key) {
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
            self.values.remove(def.key);
        }
    }

    pub fn set(&mut self, key: &str, value: SettingValue) -> Result<(), SettingError> {
        let def = self.defs.iter().find(|d| d.key == key).ok_or(SettingError::UnknownKey)?;
        def.kind.validate(&value)?;
        self.values.insert(key.to_string(), value);
        Ok(())
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    fn settings() -> PluginSettings {
        PluginSettings::new(vec![
            SettingDef::bool("on", "On", "", true),
            SettingDef::number("n", "N", "", 2.0, 0.0, 10.0),
            SettingDef::select("choice", "Choice", "", "a", &[("a", "A"), ("b", "B")]),
            SettingDef::text("text", "Text", "", "", false),
        ], BTreeMap::new())
    }
    #[test]
    fn invalid_updates_do_not_change_values() {
        let mut s = settings();
        assert_eq!(s.set("on", SettingValue::Text("false".into())), Err(SettingError::WrongType));
        assert!(s.bool("on"));
        assert_eq!(s.set("n", SettingValue::Number(f64::NAN)), Err(SettingError::OutOfRange));
        assert_eq!(s.set("n", SettingValue::Number(11.0)), Err(SettingError::OutOfRange));
        assert_eq!(s.set("choice", SettingValue::Text("c".into())), Err(SettingError::InvalidOption));
        assert_eq!(s.set("text", SettingValue::Text("x".repeat(MAX_TEXT_BYTES+1))), Err(SettingError::TextTooLong));
        assert_eq!(s.set("unknown", SettingValue::Bool(false)), Err(SettingError::UnknownKey));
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
        s.values.insert("n".into(), SettingValue::Text("bad".into()));
        s.values.insert("future".into(), SettingValue::Bool(true));
        assert_eq!(s.number("n"), 2.0);
        assert_eq!(s.values().get("future"), Some(&SettingValue::Bool(true)));
        assert_eq!(s.get("future"), SettingValue::Bool(false));
        assert_eq!(s.values().get("n"), Some(&SettingValue::Text("bad".into())));
    }
}
