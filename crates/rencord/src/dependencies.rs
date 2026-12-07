//! Deterministic dependency validation for trusted built-in plugins.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyError {
    Missing(String),
    Cycle(String),
    Conflict(String, String),
    RequiredBy(String),
    Version(String, String),
}
impl std::fmt::Display for DependencyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(id) => write!(f, "Missing dependency: {id}"),
            Self::Cycle(id) => write!(f, "Dependency cycle at {id}"),
            Self::Conflict(a, b) => write!(f, "Plugin conflict: {a} / {b}"),
            Self::RequiredBy(id) => write!(f, "Disable dependent plugin {id} first"),
            Self::Version(a, b) => write!(f, "Incompatible dependency version: {a} / {b}"),
        }
    }
}
impl std::error::Error for DependencyError {}

#[derive(Clone, Copy, Default)]
pub struct Requirements {
    pub required: &'static [&'static str],
    pub conflicts: &'static [&'static str],
}

/// Required closure plus optional ordering among selected plugins. Optional
/// dependencies are never automatically enabled and absent ones are ignored.
pub(crate) fn order<'a>(
    graph: &BTreeMap<&'a str, Requirements>,
    roots: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<&'a str>, DependencyError> {
    order_optional(graph, &BTreeMap::new(), roots)
}

pub(crate) fn order_optional<'a>(
    graph: &BTreeMap<&'a str, Requirements>,
    optional: &BTreeMap<&'a str, &'static [&'static str]>,
    roots: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<&'a str>, DependencyError> {
    fn collect<'a>(
        id: &'a str,
        graph: &BTreeMap<&'a str, Requirements>,
        selected: &mut BTreeSet<&'a str>,
    ) -> Result<(), DependencyError> {
        if !selected.insert(id) {
            return Ok(());
        }
        let node = graph
            .get(id)
            .ok_or_else(|| DependencyError::Missing(id.into()))?;
        for &dep in node.required {
            collect(dep, graph, selected)?;
        }
        Ok(())
    }
    fn visit<'a>(
        id: &'a str,
        graph: &BTreeMap<&'a str, Requirements>,
        optional: &BTreeMap<&'a str, &'static [&'static str]>,
        selected: &BTreeSet<&'a str>,
        visiting: &mut BTreeSet<&'a str>,
        done: &mut BTreeSet<&'a str>,
        out: &mut Vec<&'a str>,
    ) -> Result<(), DependencyError> {
        if done.contains(id) {
            return Ok(());
        }
        if !visiting.insert(id) {
            return Err(DependencyError::Cycle(id.into()));
        }
        let node = graph
            .get(id)
            .ok_or_else(|| DependencyError::Missing(id.into()))?;
        for &dep in node.required {
            visit(dep, graph, optional, selected, visiting, done, out)?;
        }
        for &dep in optional.get(id).copied().unwrap_or_default() {
            if selected.contains(dep) {
                visit(dep, graph, optional, selected, visiting, done, out)?;
            }
        }
        visiting.remove(id);
        done.insert(id);
        out.push(id);
        Ok(())
    }
    let roots: Vec<_> = roots.into_iter().collect();
    let mut selected = BTreeSet::new();
    for &id in &roots {
        collect(id, graph, &mut selected)?;
    }
    let mut visiting = BTreeSet::new();
    let mut done = BTreeSet::new();
    let mut out = Vec::new();
    for id in roots {
        visit(
            id,
            graph,
            optional,
            &selected,
            &mut visiting,
            &mut done,
            &mut out,
        )?;
    }
    for &id in &out {
        for &other in graph[id].conflicts {
            if done.contains(other) {
                return Err(DependencyError::Conflict(id.into(), other.into()));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn req(required: &'static [&'static str], conflicts: &'static [&'static str]) -> Requirements {
        Requirements {
            required,
            conflicts,
        }
    }
    #[test]
    fn transitive_diamond_is_ordered_once() {
        let g = BTreeMap::from([
            ("a", req(&["b", "c"], &[])),
            ("b", req(&["d"], &[])),
            ("c", req(&["d"], &[])),
            ("d", req(&[], &[])),
        ]);
        assert_eq!(order(&g, ["a"]).unwrap(), ["d", "b", "c", "a"]);
    }
    #[test]
    fn missing_and_cycles_are_rejected() {
        let g = BTreeMap::from([("a", req(&["b"], &[]))]);
        assert_eq!(order(&g, ["a"]), Err(DependencyError::Missing("b".into())));
        let g = BTreeMap::from([("a", req(&["b"], &[])), ("b", req(&["a"], &[]))]);
        assert!(matches!(order(&g, ["a"]), Err(DependencyError::Cycle(_))));
    }
    #[test]
    fn one_sided_conflict_is_symmetric_for_selection() {
        let g = BTreeMap::from([("a", req(&[], &["b"])), ("b", req(&[], &[]))]);
        assert!(matches!(
            order(&g, ["b", "a"]),
            Err(DependencyError::Conflict(_, _))
        ));
        assert_eq!(order(&g, ["a"]).unwrap(), ["a"]);
    }
}
