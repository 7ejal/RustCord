//! One opt-in adapter for a locally authored JavaScript plugin expression.
use crate::{Cx, Plugin, PluginMeta, SettingDef};
use discord::model::{Id, Message, OutgoingMessage};
use rencord_js::session::Session;
use rencord_js::{execute, HookResult};
use serde_json::json;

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

/// Independently enabled, isolated local module slots.
pub struct VencordModulePlugin {
    slot: usize,
    session: Option<Session>,
    failed: bool,
    snapshot: serde_json::Value,
}
impl VencordModulePlugin {
    pub fn new(slot: usize) -> Self {
        Self {
            slot,
            session: None,
            failed: false,
            snapshot: json!({}),
        }
    }
    fn reset(&mut self, stop: bool) {
        if let Some(mut session) = self.session.take() {
            if stop {
                let _ = session.stop();
            }
        }
        self.failed = false;
    }
    fn ensure(&mut self, cx: &Cx) -> Option<&mut Session> {
        let me = cx.me?;
        if self.failed {
            return None;
        }
        if self.session.is_none() {
            let source = cx.settings.text("source");
            if source.trim().is_empty() {
                return None;
            }
            let result = Session::new(&source, &cx.settings.text("overrides"), Some(me.0))
                .and_then(|mut s| {
                    s.set_context(&self.snapshot)?;
                    s.start()?;
                    Ok(s)
                });
            match result {
                Ok(session) => self.session = Some(session),
                Err(_) => {
                    self.reject();
                    return None;
                }
            }
        }
        self.session.as_mut()
    }
    fn reject(&mut self) {
        self.session = None;
        self.failed = true;
        log::warn!("Native Vencord module rejected; change settings or toggle to retry");
    }
    fn apply(&mut self, cx: &Cx, channel: Id, message: Option<Id>, content: &mut String) -> bool {
        let Some(session) = self.ensure(cx) else {
            return true;
        };
        match session.execute(channel.0, message.map(|id| id.0), content) {
            Ok(HookResult::Keep) => true,
            Ok(HookResult::Cancel) => false,
            Ok(HookResult::Replace(text)) => {
                *content = text;
                true
            }
            Err(_) => {
                self.reject();
                true
            }
        }
    }
    fn event(&mut self, cx: &Cx, event: &str, msg: &Message) {
        // Only data already received by this native account, no raw gateway
        // payloads, hidden channels, attachments, credentials, or host I/O.
        let Some(session) = self.ensure(cx) else {
            return;
        };
        if !session.has_event(event) {
            return;
        }
        let data = json!({
            "id":msg.id.0.to_string(),
            "channel_id":msg.channel_id.0.to_string(),
            "guild_id":msg.guild_id.map(|id|id.0.to_string()),
            "content":msg.content,
            "author":{"id":msg.author.id.0.to_string(),"username":msg.author.username},
            "timestamp":msg.timestamp,
            "edited_timestamp":msg.edited_timestamp,
        });
        if session.dispatch(event, data).is_err() {
            self.reject();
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
        PluginMeta{id:IDS[self.slot],name:NAMES[self.slot],description:"Native module sessions with message hooks, lifecycle and selected Flux events; trusted local code only.",authors:&["RustCord fork contributors"],vencord_equivalent:None,default_enabled:false}
    }
    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::text(
                "source",
                "JavaScript module",
                "Paste a trusted local module; limited native APIs, no filesystem, network or React.",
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
    fn start(&mut self, cx: &Cx) {
        self.reset(true);
        let _ = self.ensure(cx);
    }
    fn stop(&mut self, _: &Cx) {
        self.reset(true);
    }
    fn poll(&mut self, cx: &Cx) -> Option<std::time::Duration> {
        let session = self.ensure(cx)?;
        match session.poll_timers() {
            Ok(next) => next,
            Err(_) => {
                self.reject();
                None
            }
        }
    }
    fn runtime_status(&self) -> Option<String> {
        Some(if self.failed {
            "Stopped after a plugin error. Change settings or toggle to retry.".into()
        } else if let Some(session) = &self.session {
            format!(
                "Running: {}",
                session.report()["name"]
                    .as_str()
                    .unwrap_or("Imported module")
            )
        } else {
            "Not running. Enable a compatible module while signed in.".into()
        })
    }
    fn account_changed(&mut self, _: &Cx) {
        self.reset(false);
        self.snapshot = json!({});
    }
    fn native_context(&mut self, _: &Cx, snapshot: &serde_json::Value) {
        if &self.snapshot == snapshot {
            return;
        }
        let changed = self.snapshot["channel"]["id"] != snapshot["channel"]["id"]
            || self.snapshot["guild"]["id"] != snapshot["guild"]["id"];
        self.snapshot = snapshot.clone();
        if let Some(session) = self.session.as_mut() {
            let result = session.set_context(snapshot).and_then(|_| {
                if changed {
                    session.dispatch(
                        "CHANNEL_SELECT",
                        json!({
                            "channelId":snapshot["channel"]["id"],
                            "guildId":snapshot["guild"]["id"]
                        }),
                    )?;
                }
                Ok(())
            });
            if result.is_err() {
                self.reject();
            }
        }
    }
    fn settings_changed(&mut self, _: &Cx) {
        self.reset(true);
    }
    fn message_create(&mut self, cx: &Cx, msg: &mut Message) {
        self.event(cx, "MESSAGE_CREATE", msg);
    }
    fn message_update(&mut self, cx: &Cx, _: &Message, msg: &mut Message) {
        self.event(cx, "MESSAGE_UPDATE", msg);
    }
    fn message_delete(&mut self, cx: &Cx, msg: &mut Message) -> crate::DeleteAction {
        self.event(cx, "MESSAGE_DELETE", msg);
        crate::DeleteAction::Remove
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Rencord, SettingValue};
    #[test]
    fn native_module_session_lifecycle_and_account_isolation() {
        let mut r = Rencord::load(None);
        let idx = r
            .entries()
            .iter()
            .position(|e| e.meta.id == "vencord-module-1")
            .unwrap();
        let source = r#"
            import { FluxDispatcher } from "@webpack/common";
            export default {
                name: "Counter",
                n: 0,
                start() { FluxDispatcher.subscribe("MESSAGE_CREATE", () => this.n++); },
                onBeforeMessageSend(_, message) { message.content = String(this.n); }
            };
        "#;
        r.set_setting(idx, "source", SettingValue::Text(source.into()));
        r.set_me(Some(Id(100)));
        r.set_enabled(idx, true);
        let mut message = Message::default();
        r.message_create(&mut message);
        let mut out = OutgoingMessage {
            channel_id: Id(1),
            content: "hi".into(),
            ..Default::default()
        };
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "1");
        r.set_me(None);
        out.content = "unchanged".into();
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "unchanged");
        r.set_me(Some(Id(200)));
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "0");
        r.message_create(&mut message);
        r.set_enabled(idx, false);
        r.set_enabled(idx, true);
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "0");
    }
    #[test]
    fn failed_module_does_not_change_message_or_retry_until_reset() {
        let mut r = Rencord::load(None);
        let idx = r
            .entries()
            .iter()
            .position(|e| e.meta.id == "vencord-module-1")
            .unwrap();
        r.set_me(Some(Id(1)));
        r.set_setting(idx,"source",SettingValue::Text("export default {name:'Bad',onBeforeMessageSend(_,m){m.content='bad';throw Error()}}".into()));
        r.set_enabled(idx, true);
        let mut out = OutgoingMessage {
            content: "original".into(),
            ..Default::default()
        };
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "original");
        r.set_setting(
            idx,
            "source",
            SettingValue::Text(
                "export default {name:'Good',onBeforeMessageSend(_,m){m.content='new'}}".into(),
            ),
        );
        assert!(r.before_send(&mut out));
        assert_eq!(out.content, "new");
    }
}
