//! Export the real native registry rather than assuming catalog entries run.
use rencord::{plugins::builtin, SettingKind};
use serde_json::json;
fn main() {
    let rows: Vec<_> = builtin().into_iter().map(|plugin| {
        let meta = plugin.meta();
        let settings: Vec<_> = plugin.settings().into_iter().map(|d| {
            let kind = match d.kind {
                SettingKind::Bool { default } => json!({"type":"boolean","default":default}),
                SettingKind::Text { default, multiline, .. } => json!({"type":"string","default":default,"multiline":multiline}),
                SettingKind::Number { default, min, max } => json!({"type":"number","default":default,"min":min,"max":max}),
                SettingKind::Select { default, options } => json!({"type":"select","default":default,"values":options.iter().map(|(v,_)|v).collect::<Vec<_>>()}),
            };
            json!({"key":d.key,"schema":kind})
        }).collect();
        json!({"id":meta.id,"name":meta.name,"vencord":meta.vencord_equivalent,"default_enabled":meta.default_enabled,"settings":settings})
    }).collect();
    println!("{}", serde_json::to_string_pretty(&rows).unwrap());
}
