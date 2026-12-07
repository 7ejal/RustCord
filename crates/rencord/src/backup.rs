//! Local, settings-only backup. No grants, enablement, account data, or tokens.
use crate::{descriptor::SettingsChange, SettingValue};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_BACKUP_BYTES: usize = 256 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SettingsBackup {
    pub format: u32,
    pub plugin: String,
    pub schema: u32,
    pub values: BTreeMap<String, SettingValue>,
}

#[derive(Clone, Debug)]
pub struct BackupPreview {
    pub(crate) index: usize,
    pub(crate) plugin: &'static str,
    pub(crate) revision: u64,
    pub(crate) account: u64,
    pub(crate) values: BTreeMap<String, SettingValue>,
    pub(crate) changes: Vec<SettingsChange>,
}
impl BackupPreview {
    pub fn plugin(&self) -> &str {
        self.plugin
    }
    pub fn changes(&self) -> &[SettingsChange] {
        &self.changes
    }
}
