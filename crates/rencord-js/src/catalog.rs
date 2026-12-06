//! Factual plugin inventory from Vencord's published devbuild metadata.
//! Source: asset 838534036; SHA256 aa0990a35ba4d443451c50c5fb00b1351e981ddd2e8a2a9f9e18f4372b439318.
//! This inventory is not a plugin implementation or a compatibility claim.
use std::sync::OnceLock;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginRecord {
    pub name: String,
    pub target: String,
    pub patches: bool,
    pub required: bool,
    pub tags: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compatibility {
    NativePort,
    WebCandidate,
    TargetSpecific,
}
impl Compatibility {
    pub fn label(self) -> &'static str {
        match self {
            Self::NativePort => "Native implementation (parity unverified)",
            Self::WebCandidate => "Native implementation needed",
            Self::TargetSpecific => "Target-specific / not supported",
        }
    }
}
impl PluginRecord {
    pub fn compatibility(&self, native: bool) -> Compatibility {
        if native {
            Compatibility::NativePort
        } else if matches!(self.target.as_str(), "any" | "web" | "browser") {
            Compatibility::WebCandidate
        } else {
            Compatibility::TargetSpecific
        }
    }
    /// Metadata-based native backlog classification, not a runtime compatibility test.
    pub fn native_requirement(&self, native: bool) -> &'static str {
        if native {
            "Native implementation"
        } else if !matches!(self.target.as_str(), "any" | "web" | "browser") {
            "Host-specific implementation needed"
        } else if self.patches {
            "Native patch port needed"
        } else {
            "Plugin source and API audit needed"
        }
    }
    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_lowercase();
        self.name.to_lowercase().contains(&q)
            || self.tags.iter().any(|tag| tag.to_lowercase().contains(&q))
    }
}
pub fn catalog() -> &'static [PluginRecord] {
    static RECORDS: OnceLock<Vec<PluginRecord>> = OnceLock::new();
    RECORDS.get_or_init(|| {
        let rows: Vec<(String, String, bool, bool)> =
            serde_json::from_str(include_str!("catalog.json"))
                .expect("validated embedded Vencord metadata");
        let categories: std::collections::HashMap<String, Vec<String>> =
            serde_json::from_str(include_str!("catalog_categories.json"))
                .expect("validated catalog tags");
        rows.into_iter()
            .map(|(name, target, patches, required)| PluginRecord {
                tags: categories.get(&name).cloned().unwrap_or_default(),
                name,
                target,
                patches,
                required,
            })
            .collect()
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn complete_unique_inventory() {
        let rows = catalog();
        assert_eq!(rows.len(), 174);
        assert_eq!(
            rows.iter()
                .map(|p| p.name.as_str())
                .collect::<std::collections::HashSet<_>>()
                .len(),
            174
        );
        assert!(rows.iter().all(|p| !p.name.is_empty()));
    }
    #[test]
    fn search_is_case_insensitive() {
        assert!(catalog()
            .iter()
            .find(|p| p.name == "ClearURLs")
            .unwrap()
            .matches("clearurls"));
    }
    #[test]
    fn no_web_claim_for_desktop() {
        let p = catalog()
            .iter()
            .find(|p| p.name == "AutoDNDWhilePlaying")
            .unwrap();
        assert_eq!(p.compatibility(false), Compatibility::TargetSpecific);
    }
    #[test]
    fn general_plugin_is_only_candidate() {
        let p = catalog().iter().find(|p| p.name == "ClearURLs").unwrap();
        assert_eq!(p.compatibility(false), Compatibility::WebCandidate);
        assert_eq!(p.compatibility(true), Compatibility::NativePort);
    }
    #[test]
    fn core_and_target_metadata_preserved() {
        assert!(catalog().iter().any(|p| p.required));
        assert!(catalog().iter().any(|p| p.patches));
        assert!(catalog().iter().any(|p| p.target == "vesktop"));
    }
}
