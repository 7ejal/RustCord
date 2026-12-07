//! Stable, validated native registration metadata.
use crate::{PluginMeta, SettingDef, SettingValue};
use std::collections::{BTreeMap, BTreeSet};

pub const SDK_API_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u16, pub u16, pub u16);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VersionRange {
    pub min: Version,
    pub max_exclusive: Version,
}
impl VersionRange {
    pub fn contains(self, version: Version) -> bool {
        self.min <= version && version < self.max_exclusive
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DependencyVersion {
    pub id: &'static str,
    pub range: VersionRange,
}

#[derive(Clone, Copy, Debug)]
pub struct Descriptor {
    pub version: Version,
    pub sdk_min: u32,
    pub sdk_max: u32,
    pub schema_version: u32,
    pub storage_schema_version: u32,
    pub optional_dependencies: &'static [&'static str],
    pub dependency_versions: &'static [DependencyVersion],
    pub category: &'static str,
    pub platforms: &'static [Platform],
}
impl Default for Descriptor {
    fn default() -> Self {
        Self {
            version: Version(0, 1, 0),
            sdk_min: SDK_API_VERSION,
            sdk_max: SDK_API_VERSION,
            schema_version: 0,
            storage_schema_version: 0,
            optional_dependencies: &[],
            dependency_versions: &[],
            category: "General",
            platforms: &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOS,
    Linux,
    Other,
}
impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOS
        } else if cfg!(target_os = "linux") {
            Self::Linux
        } else {
            Self::Other
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeState {
    Disabled,
    Starting,
    Running,
    Stopping,
    Failed,
    Quarantined,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsChange {
    pub key: String,
    pub scope: crate::SettingScope,
    pub old_value: SettingValue,
    pub new_value: SettingValue,
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

pub(crate) fn validate(
    meta: &PluginMeta,
    descriptor: Descriptor,
    defs: &[SettingDef],
) -> Result<(), String> {
    if !valid_id(meta.id) || meta.name.trim().is_empty() {
        return Err("Invalid plugin identity".into());
    }
    if !descriptor.platforms.is_empty() && !descriptor.platforms.contains(&Platform::current()) {
        return Err("Unsupported native platform".into());
    }
    if descriptor.category.trim().is_empty()
        || descriptor.category.len() > 64
        || descriptor.category.chars().any(char::is_control)
    {
        return Err("Invalid plugin category".into());
    }
    if !(descriptor.sdk_min..=descriptor.sdk_max).contains(&SDK_API_VERSION) {
        return Err("Unsupported SDK API version".into());
    }
    let mut keys = BTreeSet::new();
    for def in defs {
        if !valid_id(def.key) || !keys.insert(def.key) {
            return Err(format!("Invalid or duplicate setting: {}", def.key));
        }
        def.kind
            .validate(&def.kind.default_value())
            .map_err(|e| format!("Invalid default for {}: {e}", def.key))?;
        if let crate::SettingKind::Select { options, .. } = &def.kind {
            let mut choices = BTreeSet::new();
            if options.iter().any(|(key, _)| !choices.insert(key)) {
                return Err(format!("Duplicate selection value: {}", def.key));
            }
        }
    }
    for def in defs {
        for condition in [def.visible_when.as_ref(), def.enabled_when.as_ref()]
            .into_iter()
            .flatten()
        {
            let Some(other) = defs.iter().find(|d| d.key == condition.key) else {
                return Err(format!("Unknown condition for {}", def.key));
            };
            if other.key == def.key || other.kind.validate(&condition.equals).is_err() {
                return Err(format!("Invalid setting condition for {}", def.key));
            }
        }
    }
    let mut ids = BTreeSet::new();
    for &id in descriptor.optional_dependencies {
        if !valid_id(id) || id == meta.id || !ids.insert(id) {
            return Err("Invalid optional dependency".into());
        }
    }
    ids.clear();
    for dependency in descriptor.dependency_versions {
        if !valid_id(dependency.id)
            || dependency.id == meta.id
            || dependency.range.min >= dependency.range.max_exclusive
            || !ids.insert(dependency.id)
        {
            return Err("Invalid dependency version range".into());
        }
    }
    Ok(())
}

pub type SettingsValues = BTreeMap<String, SettingValue>;
