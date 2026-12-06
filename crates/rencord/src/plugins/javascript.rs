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

/// Four independently enabled local module slots. No automatic downloading or execution.
pub struct VencordModulePlugin {
    slot: usize,
    failed_config: Option<(String, String)>,
}
impl VencordModulePlugin {
    pub fn new(slot: usize) -> Self {
        Self {
            slot,
            failed_config: None,
        }
    }
    fn apply(&mut self, cx: &Cx, channel: Id, message: Option<Id>, content: &mut String) -> bool {
        let source = cx.settings.text("source");
        let overrides = cx.settings.text("overrides");
        if source.trim().is_empty()
            || self
                .failed_config
                .as_ref()
                .is_some_and(|(s, o)| s == &source && o == &overrides)
        {
            return true;
        }
        match rencord_js::translator::execute(
            &source,
            &overrides,
            channel.0,
            message.map(|id| id.0),
            content,
        ) {
            Ok(HookResult::Keep) => true,
            Ok(HookResult::Cancel) => false,
            Ok(HookResult::Replace(text)) => {
                *content = text;
                true
            }
            Err(_) => {
                self.failed_config = Some((source, overrides));
                log::warn!(
                    "Native Vencord module rejected; change source/settings or toggle it to retry"
                );
                true
            }
        }
    }
}
impl Plugin for VencordModulePlugin {
    fn meta(&self) -> PluginMeta {
        const IDS: [&str; 4] = [
            "vencord-module-1",
            "vencord-module-2",
            "vencord-module-3",
            "vencord-module-4",
        ];
        const NAMES: [&str; 4] = [
            "Vencord Import 1",
            "Vencord Import 2",
            "Vencord Import 3",
            "Vencord Import 4",
        ];
        PluginMeta{id:IDS[self.slot],name:NAMES[self.slot],description:"Native compatibility for synchronous Vencord message hooks; paste a trusted local JavaScript module.",authors:&["RustCord fork contributors"],vencord_equivalent:None,default_enabled:false}
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::text(
                "source",
                "JavaScript module",
                "Paste a trusted local module; no filesystem, network, Webpack or React APIs.",
                "",
                true,
            ),
            SettingDef::text(
                "overrides",
                "Settings JSON",
                "Optional object containing values for supported plugin settings.",
                "{}",
                true,
            ),
        ]
    }
    fn start(&mut self, _: &Cx) {
        self.failed_config = None;
    }
    fn stop(&mut self, _: &Cx) {
        self.failed_config = None;
    }
    fn before_send(&mut self, cx: &Cx, msg: &mut OutgoingMessage) -> bool {
        self.apply(cx, msg.channel_id, None, &mut msg.content)
    }
    fn before_edit_with_id(
        &mut self,
        cx: &Cx,
        channel: Id,
        message: Id,
        content: &mut String,
    ) -> bool {
        self.apply(cx, channel, Some(message), content)
    }
}
