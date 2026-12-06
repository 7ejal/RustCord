//! One opt-in adapter for a locally authored JavaScript plugin expression.
use crate::{Cx, Plugin, PluginMeta, SettingDef};
use discord::model::{Id, OutgoingMessage};
use rencord_js::{execute, HookResult};

#[derive(Default)]
pub struct JavaScriptPlugin {
    failed_source: Option<String>,
}
impl JavaScriptPlugin {
    fn apply(&mut self, cx: &Cx, hook: &str, content: &mut String) -> bool {
        let source = cx.settings.text("source");
        if source.trim().is_empty() || self.failed_source.as_deref() == Some(source.as_str()) {
            return true;
        }
        match execute(&source, hook, content) {
            Ok(HookResult::Keep) => true,
            Ok(HookResult::Cancel) => false,
            Ok(HookResult::Replace(text)) => {
                *content = text;
                true
            }
            Err(_) => {
                // Do not log plugin source or message content. Fail open.
                log::warn!(
                    "Rencord JavaScript plugin failed; edit its source or toggle it to retry"
                );
                self.failed_source = Some(source);
                true
            }
        }
    }
}
impl Plugin for JavaScriptPlugin {
    fn meta(&self) -> PluginMeta {
        PluginMeta { id:"native-js", name:"Native JavaScript (experimental)",
            description:"Runs a trusted, adapted Vencord-style JavaScript expression on outgoing messages only. No browser or desktop APIs.",
            authors:&["RustCord fork contributors"], vencord_equivalent:None, default_enabled:false }
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![SettingDef::text("source","Plugin expression","Local code only; enabled plugins may modify or cancel outgoing messages. This is not full Vencord compatibility.","definePlugin({beforeSend: m => m.content})",true)]
    }
    fn start(&mut self, _: &Cx) {
        self.failed_source = None;
    }
    fn stop(&mut self, _: &Cx) {
        self.failed_source = None;
    }
    fn before_send(&mut self, cx: &Cx, msg: &mut OutgoingMessage) -> bool {
        self.apply(cx, "beforeSend", &mut msg.content)
    }
    fn before_edit(&mut self, cx: &Cx, _: Id, content: &mut String) -> bool {
        self.apply(cx, "beforeEdit", content)
    }
}
