//! Local slash commands. All invocations are namespaced and never sent to Discord.
use crate::{
    events::StoreView,
    services::{Capability, HostAction},
};
use discord::model::Id;
use std::collections::{BTreeMap, BTreeSet};

pub const PREFIX: &str = "/rencord";
pub fn is_local(input: &str) -> bool {
    let text = input.trim_start();
    text == PREFIX
        || text
            .strip_prefix(PREFIX)
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArgumentKind {
    Text { max_bytes: usize },
    Integer { min: i32, max: i32 },
    Boolean,
    Choice(&'static [&'static str]),
    User,
    Channel,
    Role,
}
#[derive(Clone, Copy, Debug)]
pub struct ArgumentSpec {
    pub name: &'static str,
    pub kind: ArgumentKind,
    pub required: bool,
    pub default: Option<&'static str>,
}
#[derive(Clone, Copy, Debug)]
pub struct LocalCommand {
    /// Single command or a two-part subcommand, e.g. "clock set".
    pub path: &'static str,
    pub description: &'static str,
    pub args: &'static [ArgumentSpec],
    pub capability: Option<Capability>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentValue {
    Text(String),
    Integer(i32),
    Boolean(bool),
    Choice(String),
    User(Id),
    Channel(Id),
    Role(Id),
}
pub type Arguments = BTreeMap<&'static str, ArgumentValue>;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LocalResult {
    Noop,
    Text(String),
    Action(HostAction),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub command: String,
    pub description: &'static str,
}
/// Host-reserved Ctrl/Command+Shift+F6..F12 slots. Collisions are not
/// resolved by registration order: both bindings are inactive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShortcutSpec {
    pub function_key: u8,
    pub path: &'static str,
}
pub(crate) fn valid_shortcuts(shortcuts: &[ShortcutSpec], commands: &[LocalCommand]) -> bool {
    let mut keys = BTreeSet::new();
    shortcuts.len() <= 7
        && shortcuts.iter().all(|s| {
            (6..=12).contains(&s.function_key)
                && keys.insert(s.function_key)
                && commands
                    .iter()
                    .any(|c| c.path == s.path && c.args.iter().all(|a| !a.required))
        })
}

fn valid_word(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}
fn parse(kind: ArgumentKind, text: &str, store: Option<&dyn StoreView>) -> Option<ArgumentValue> {
    use ArgumentKind::*;
    Some(match kind {
        Text { max_bytes } if text.len() <= max_bytes && !text.chars().any(char::is_control) => {
            ArgumentValue::Text(text.into())
        }
        Integer { min, max } => {
            let n = text.parse::<i32>().ok()?;
            if n < min || n > max {
                return None;
            }
            ArgumentValue::Integer(n)
        }
        Boolean => ArgumentValue::Boolean(match text {
            "true" => true,
            "false" => false,
            _ => return None,
        }),
        Choice(choices) if choices.contains(&text) => ArgumentValue::Choice(text.into()),
        User => {
            let id = Id(text.parse().ok()?);
            store?.user(id)?;
            ArgumentValue::User(id)
        }
        Channel => {
            let id = Id(text.parse().ok()?);
            store?.channel(id)?;
            ArgumentValue::Channel(id)
        }
        Role => {
            let id = Id(text.parse().ok()?);
            let s = store?;
            s.role(s.selected_guild()?, id)?;
            ArgumentValue::Role(id)
        }
        _ => return None,
    })
}
pub(crate) fn valid_specs(specs: &[LocalCommand], capabilities: &[Capability]) -> bool {
    if specs.len() > 32 {
        return false;
    }
    let mut paths = BTreeSet::new();
    for spec in specs {
        let words: Vec<_> = spec.path.split(' ').collect();
        if words.len() > 2
            || !words.iter().all(|w| valid_word(w))
            || !paths.insert(spec.path)
            || spec.description.is_empty()
            || spec.description.len() > 160
            || spec.description.chars().any(char::is_control)
            || spec.args.len() > 8
            || spec.capability.is_some_and(|cap| {
                cap == Capability::LocalPreferenceWrite || !capabilities.contains(&cap)
            })
        {
            return false;
        }
        let mut keys = BTreeSet::new();
        for a in spec.args {
            if !valid_word(a.name) || !keys.insert(a.name) || (a.required && a.default.is_some()) {
                return false;
            }
            let valid = match a.kind {
                ArgumentKind::Text { max_bytes } => (1..=4096).contains(&max_bytes),
                ArgumentKind::Integer { min, max } => min <= max,
                ArgumentKind::Choice(choices) => {
                    !choices.is_empty()
                        && choices.len() <= 32
                        && choices.iter().all(|c| {
                            !c.is_empty() && c.len() <= 64 && !c.chars().any(char::is_control)
                        })
                        && choices.iter().collect::<BTreeSet<_>>().len() == choices.len()
                }
                _ => true,
            };
            if !valid || a.default.is_some_and(|v| parse(a.kind, v, None).is_none()) {
                return false;
            }
        }
    }
    true
}
/// Simple bounded shell-like quoting, no shell execution or expansion.
pub(crate) fn tokenize(input: &str) -> Result<Vec<String>, String> {
    if input.len() > 8192 {
        return Err("Local command too long".into());
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut escaped = false;
    for c in input.chars() {
        if c.is_control() {
            return Err("Control character in local command".into());
        }
        if escaped {
            word.push(c);
            escaped = false;
            started = true;
            continue;
        }
        match c {
            '\\' => {
                escaped = true;
                started = true;
            }
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
        if words.len() > 12 {
            return Err("Too many command arguments".into());
        }
    }
    if quoted || escaped {
        return Err("Unclosed quote or escape".into());
    }
    if started {
        words.push(word);
    }
    Ok(words)
}
pub(crate) fn arguments(
    spec: &LocalCommand,
    words: &[String],
    store: &dyn StoreView,
) -> Result<Arguments, String> {
    let mut values = Arguments::new();
    for word in words {
        let (name, value) = word.split_once('=').ok_or("Use name=value arguments")?;
        let def = spec
            .args
            .iter()
            .find(|a| a.name == name)
            .ok_or("Unknown argument")?;
        let value = parse(def.kind, value, Some(store))
            .ok_or_else(|| format!("Invalid argument: {}", def.name))?;
        if values.insert(def.name, value).is_some() {
            return Err("Duplicate argument".into());
        }
    }
    for def in spec.args {
        if !values.contains_key(def.name) {
            if let Some(default) = def.default {
                values.insert(
                    def.name,
                    parse(def.kind, default, Some(store)).ok_or("Invalid default")?,
                );
            } else if def.required {
                return Err(format!("Missing argument: {}", def.name));
            }
        }
    }
    Ok(values)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn namespace_and_quoting() {
        assert!(is_local(" /rencord example"));
        assert!(is_local("/rencord"));
        assert!(!is_local("/rencord-other"));
        assert_eq!(
            tokenize(r#"demo say text="hello world" n=3"#).unwrap(),
            ["demo", "say", "text=hello world", "n=3"]
        );
        assert!(tokenize("x=\"unterminated").is_err());
        assert!(tokenize("x\n").is_err());
    }
}
