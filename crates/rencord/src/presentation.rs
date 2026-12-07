//! Local-only message presentation. The authoritative message is never modified.
use crate::services::Tone;
use crate::tasks::Scope;
use discord::model::Id;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Annotation {
    pub text: String,
    pub tone: Tone,
}
impl Annotation {
    pub(crate) fn valid(&self) -> bool {
        !self.text.trim().is_empty()
            && self.text.len() <= 256
            && !self.text.chars().any(char::is_control)
    }
}
pub(crate) type Request = (Id, Id, Option<Annotation>);
#[derive(Clone, Debug)]
pub struct RenderedAnnotation {
    pub plugin: &'static str,
    pub annotation: Annotation,
}
#[derive(Default)]
pub(crate) struct Presentation {
    values: BTreeMap<(usize, Id, Id), (Scope, Annotation)>,
    pub revision: u64,
}
impl Presentation {
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
    pub fn apply(
        &mut self,
        scope: Scope,
        (channel, message, annotation): Request,
    ) -> Result<(), &'static str> {
        let key = (scope.plugin, channel, message);
        if let Some(annotation) = annotation {
            if !annotation.valid() {
                return Err("Invalid message annotation");
            }
            if !self.values.contains_key(&key)
                && (self.values.len() >= 256
                    || self.values.keys().filter(|k| k.0 == scope.plugin).count() >= 32)
            {
                return Err("Annotation quota exceeded");
            }
            self.values.insert(key, (scope, annotation));
        } else if self.values.remove(&key).is_none() {
            return Ok(());
        }
        self.revision = self.revision.wrapping_add(1);
        Ok(())
    }
    pub fn invalidate(&mut self, channel: Id, message: Id) {
        let n = self.values.len();
        self.values
            .retain(|(_, c, m), _| *c != channel || *m != message);
        if n != self.values.len() {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub fn retain_visible(&mut self, store: &dyn crate::events::StoreView) {
        let n = self.values.len();
        self.values
            .retain(|(_, c, m), _| store.message(*c, *m).is_some());
        if n != self.values.len() {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub fn retain(&mut self, valid: impl Fn(Scope) -> bool) {
        let n = self.values.len();
        self.values.retain(|_, (scope, _)| valid(*scope));
        if n != self.values.len() {
            self.revision = self.revision.wrapping_add(1);
        }
    }
    pub fn get(&self, channel: Id, message: Id) -> impl Iterator<Item = (Scope, &Annotation)> {
        self.values
            .iter()
            .filter(move |((_, c, m), _)| *c == channel && *m == message)
            .map(|(_, (scope, a))| (*scope, a))
            .take(8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn annotations_are_bounded_and_scoped() {
        let mut p = Presentation::default();
        let scope = Scope {
            plugin: 0,
            account: 1,
            activation: 1,
        };
        let a = Annotation {
            text: "Local note".into(),
            tone: Tone::Muted,
        };
        for i in 1..=32 {
            p.apply(scope, (Id(1), Id(i), Some(a.clone()))).unwrap();
        }
        assert!(p.apply(scope, (Id(1), Id(33), Some(a.clone()))).is_err());
        assert_eq!(p.get(Id(1), Id(2)).count(), 1);
        let revision = p.revision;
        p.invalidate(Id(1), Id(2));
        assert_ne!(p.revision, revision);
        assert_eq!(p.get(Id(1), Id(2)).count(), 0);
        p.retain(|s| s.activation == 2);
        assert_eq!(p.get(Id(1), Id(1)).count(), 0);
    }
}
