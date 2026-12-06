//! Deterministic dependency validation for trusted built-in plugins.
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyError {
    Missing(String),
    Cycle(String),
    Conflict(String, String),
    RequiredBy(String),
}
impl std::fmt::Display for DependencyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(id) => write!(f, "Missing dependency: {id}"),
            Self::Cycle(id) => write!(f, "Dependency cycle at {id}"),
            Self::Conflict(a, b) => write!(f, "Plugin conflict: {a} / {b}"),
            Self::RequiredBy(id) => write!(f, "Disable dependent plugin {id} first"),
        }
    }
}
impl std::error::Error for DependencyError {}

#[derive(Clone, Copy, Default)]
pub struct Requirements {
    pub required: &'static [&'static str],
    pub conflicts: &'static [&'static str],
}

/// Returns prerequisites first, with each ID appearing once. Independent
/// roots retain the supplied order; prerequisite lists retain declaration order.
pub(crate) fn order<'a>(
    graph: &BTreeMap<&'a str, Requirements>,
    roots: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<&'a str>, DependencyError> {
    fn visit<'a>(
        id: &'a str,
        graph: &BTreeMap<&'a str, Requirements>,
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
            visit(dep, graph, visiting, done, out)?;
        }
        visiting.remove(id);
        done.insert(id);
        out.push(id);
        Ok(())
    }
    let mut visiting = BTreeSet::new();
    let mut done = BTreeSet::new();
    let mut out = Vec::new();
    for id in roots {
        visit(id, graph, &mut visiting, &mut done, &mut out)?;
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
