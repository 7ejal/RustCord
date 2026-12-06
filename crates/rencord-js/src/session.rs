//! Stateful native compatibility runtime. This is intentionally a narrow,
//! local-only adapter, not a replica of the Discord Webpack/React environment.
use crate::{HookResult, MAX_SOURCE, MAX_TEXT};
use rquickjs::{
    loader::{Loader, Resolver},
    module::Declared,
    Context, Ctx, Error, Module, Object, Promise, Runtime, Value,
};
use serde_json::{json, Value as Json};
use std::time::{Duration, Instant};

const ERROR: &str = "Native plugin failed: unsupported API, invalid code, or resource limit";
const MESSAGE_EVENTS: &str = r#"
export function addMessagePreSendListener(f){if(typeof f!=='function')throw TypeError();globalThis.__rcSend.add(f);return f;}
export function removeMessagePreSendListener(f){return globalThis.__rcSend.delete(f);}
export function addMessagePreEditListener(f){if(typeof f!=='function')throw TypeError();globalThis.__rcEdit.add(f);return f;}
export function removeMessagePreEditListener(f){return globalThis.__rcEdit.delete(f);}
"#;
const STORES: &str = r#"
const snapshot=()=>globalThis.__rcContext??{};
const copy=v=>v==null?null:JSON.parse(JSON.stringify(v));
export const UserStore=Object.freeze({
    getCurrentUser(){return copy(snapshot().user)??(globalThis.__rcMe===null?null:{id:globalThis.__rcMe});},
    getUser(id){const u=this.getCurrentUser();return u?.id===id?u:undefined;}
});
export const ChannelStore=Object.freeze({getChannel(id){const c=snapshot().channel;return c?.id===id?copy(c):undefined;}});
export const GuildStore=Object.freeze({getGuild(id){const g=snapshot().guild;return g?.id===id?copy(g):undefined;}});
export const SelectedChannelStore=Object.freeze({getChannelId(){return snapshot().channel?.id;}});
export const SelectedGuildStore=Object.freeze({getGuildId(){return snapshot().guild?.id;}});
"#;
fn source_for(name: &str) -> Option<&'static str> {
    match name {
        "@api/MessageEvents" => Some(MESSAGE_EVENTS),
        "@webpack/common" => Some(STORES),
        _ => crate::translator::source_for(name),
    }
}
struct Api;
impl Resolver for Api {
    fn resolve<'js>(&mut self, _: &Ctx<'js>, base: &str, name: &str) -> rquickjs::Result<String> {
        if source_for(name).is_some() {
            Ok(name.into())
        } else {
            Err(Error::new_resolving(base, name))
        }
    }
}
impl Loader for Api {
    fn load<'js>(&mut self, cx: &Ctx<'js>, name: &str) -> rquickjs::Result<Module<'js, Declared>> {
        Module::declare(
            cx.clone(),
            name,
            source_for(name).ok_or_else(|| Error::new_loading(name))?,
        )
    }
}
const INIT: &str = "globalThis.__rcSend = new Set(); globalThis.__rcEdit = new Set(); globalThis.__rcContext = {};";
const VALIDATE: &str = r#"(() => {
    const p=globalThis.__rcPlugin;
    if(!p||typeof p!=='object'||typeof p.name!=='string'||!p.name.trim()||p.name.length>128)throw Error('Invalid plugin');
    for(const k of ['patches','commands','contextMenus','dependencies','renderMessageAccessory','renderChatBarButton','onMessageClick','renderMemberListDecorator','settingsAboutComponent','required','enabledByDefault']){
        if(k in p&&p[k]!=null&&p[k]!==false&&!(Array.isArray(p[k])&&!p[k].length))throw Error('Unsupported '+k);
    }
    for(const k of ['start','stop','onBeforeMessageSend','onBeforeMessageEdit'])if(k in p&&typeof p[k]!=='function')throw Error('Invalid '+k);
    const flux=p.flux??{};
    if(typeof flux!=='object'||Array.isArray(flux))throw Error('Invalid flux');
    for(const [k,v] of Object.entries(flux))if(!['MESSAGE_CREATE','MESSAGE_UPDATE','MESSAGE_DELETE','CHANNEL_SELECT'].includes(k)||typeof v!=='function')throw Error('Unsupported flux event');
    const report={name:p.name,send:typeof p.onBeforeMessageSend==='function',edit:typeof p.onBeforeMessageEdit==='function',start:typeof p.start==='function',stop:typeof p.stop==='function',flux:Object.keys(flux)};
    if(!report.send&&!report.edit&&!report.start&&!report.flux.length&&!globalThis.__rcSend.size&&!globalThis.__rcEdit.size)throw Error('No supported hook');
    return JSON.stringify(report);
})()"#;
const START: &str = "(async()=>{await globalThis.__rcPlugin.start?.();return 'ok'})()";
const STOP: &str = "(async()=>{await globalThis.__rcPlugin.stop?.();return 'ok'})()";
const CALL: &str = r#"(async()=>{
    const p=globalThis.__rcPlugin,input=globalThis.__rcInput;
    const msg={content:input.content};
    const hook=input.edit?p.onBeforeMessageEdit:p.onBeforeMessageSend;
    const listeners=Array.from(input.edit?globalThis.__rcEdit:globalThis.__rcSend);
    if(listeners.length>32)throw Error('Too many listeners');
    if(typeof hook==='function'&&!listeners.includes(hook))listeners.push(hook.bind(p));
    for(const f of listeners){
        const result=await(input.edit?f(input.channel,input.message,msg):f(input.channel,msg,undefined,undefined));
        if(result!==undefined&&(typeof result!=='object'||result===null||typeof result.cancel!=='boolean'))throw Error('Unsupported hook result');
        if(result?.cancel)return JSON.stringify({kind:'cancel'});
        if(Object.keys(msg).some(k=>k!=='content')||typeof msg.content!=='string')throw Error('Only message content may change');
    }
    return JSON.stringify(msg.content===input.content?{kind:'keep'}:{kind:'replace',content:msg.content});
})()"#;
const EVENT: &str = r#"(async()=>{
    const p=globalThis.__rcPlugin,input=globalThis.__rcInput;
    const f=p.flux?.[input.type];
    if(typeof f==='function')await f.call(p,input);
    return 'ok';
})()"#;
const FLAGS: &str = r#"JSON.stringify({send:typeof globalThis.__rcPlugin.onBeforeMessageSend==='function'||globalThis.__rcSend.size>0,edit:typeof globalThis.__rcPlugin.onBeforeMessageEdit==='function'||globalThis.__rcEdit.size>0})"#;

fn deadline(rt: &Runtime) -> Instant {
    let end = Instant::now() + Duration::from_millis(25);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= end)));
    end
}
fn settle<'js, T: rquickjs::FromJs<'js>>(
    ctx: &Ctx<'js>,
    p: Promise<'js>,
    end: Instant,
) -> Result<T, String> {
    for _ in 0..128 {
        if Instant::now() >= end {
            return Err(ERROR.into());
        }
        if let Some(result) = p.result::<T>() {
            return result.map_err(|_| ERROR.into());
        }
        if !ctx.execute_pending_job() {
            break;
        }
    }
    Err("Plugin promise did not settle within its local job budget".into())
}

pub struct Session {
    // Drop the context before its runtime.
    cx: Context,
    rt: Runtime,
    report: Json,
    started: bool,
}
impl Session {
    pub fn new(source: &str, overrides: &str, me: Option<u64>) -> Result<Self, String> {
        if source.len() > MAX_SOURCE || overrides.len() > MAX_TEXT {
            return Err("Source or settings too large".into());
        }
        let settings: Json = serde_json::from_str(if overrides.trim().is_empty() {
            "{}"
        } else {
            overrides
        })
        .map_err(|_| "Settings must be a JSON object")?;
        if !settings.is_object() {
            return Err("Settings must be a JSON object".into());
        }
        let rt = Runtime::new().map_err(|_| ERROR)?;
        rt.set_memory_limit(16 * 1024 * 1024);
        rt.set_max_stack_size(256 * 1024);
        rt.set_loader(Api, Api);
        let end = deadline(&rt);
        let cx = Context::full(&rt).map_err(|_| ERROR)?;
        let report = cx.with(|ctx| -> Result<Json, String> {
            let err = |_| ERROR.to_string();
            let settings: Value = ctx
                .json_parse(serde_json::to_string(&settings).unwrap())
                .map_err(err)?;
            let user: Value = ctx
                .json_parse(json!(me.map(|x| x.to_string())).to_string())
                .map_err(err)?;
            ctx.globals().set("__rcOverrides", settings).map_err(err)?;
            ctx.globals().set("__rcMe", user).map_err(err)?;
            ctx.eval::<(), _>(INIT).map_err(err)?;
            let (module, p) = Module::declare(ctx.clone(), "local-plugin.mjs", source)
                .map_err(err)?
                .eval()
                .map_err(err)?;
            settle::<()>(&ctx, p, end)?;
            let plugin: Object = module.get("default").map_err(err)?;
            ctx.globals().set("__rcPlugin", plugin).map_err(err)?;
            let raw: String = ctx.eval(VALIDATE).map_err(err)?;
            serde_json::from_str(&raw).map_err(|_| ERROR.into())
        })?;
        Ok(Self {
            cx,
            rt,
            report,
            started: false,
        })
    }
    pub fn report(&self) -> &Json {
        &self.report
    }
    fn eval(&self, code: &str, input: Option<Json>) -> Result<String, String> {
        let end = deadline(&self.rt);
        self.cx.with(|ctx| {
            let err = |_| ERROR.to_string();
            if let Some(value) = input {
                let v: Value = ctx.json_parse(value.to_string()).map_err(err)?;
                ctx.globals().set("__rcInput", v).map_err(err)?;
            }
            let result = ctx
                .eval::<Promise, _>(code)
                .map_err(err)
                .and_then(|p| settle(&ctx, p, end));
            let _ = ctx.globals().remove("__rcInput");
            result
        })
    }
    pub fn start(&mut self) -> Result<(), String> {
        if !self.started {
            self.eval(START, None)?;
            self.started = true;
        }
        Ok(())
    }
    pub fn stop(&mut self) -> Result<(), String> {
        if self.started {
            self.started = false;
            self.eval(STOP, None)?;
        }
        Ok(())
    }
    /// A bounded, host-selected snapshot; no arbitrary access to account data.
    pub fn set_context(&mut self, snapshot: &Json) -> Result<(), String> {
        let encoded = snapshot.to_string();
        if encoded.len() > 16384 || !snapshot.is_object() {
            return Err("Invalid native context".into());
        }
        deadline(&self.rt);
        self.cx.with(|ctx| {
            let value: Value = ctx.json_parse(encoded).map_err(|_| ERROR)?;
            ctx.globals()
                .set("__rcContext", value)
                .map_err(|_| ERROR.into())
        })
    }
    pub fn has_event(&self, event: &str) -> bool {
        self.report["flux"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(event)))
    }
    pub fn dispatch(&mut self, event: &str, message: Json) -> Result<(), String> {
        if !self.started {
            return Err("Session not started".into());
        }
        if !self.has_event(event) {
            return Ok(());
        }
        if !matches!(
            event,
            "MESSAGE_CREATE" | "MESSAGE_UPDATE" | "MESSAGE_DELETE" | "CHANNEL_SELECT"
        ) {
            return Err("Unsupported event".into());
        }
        if message.to_string().len() > MAX_TEXT * 6 + 4096 {
            return Err("Event exceeds limit".into());
        }
        let mut value = json!({"type":event});
        if event == "MESSAGE_DELETE" {
            value["id"] = message["id"].clone();
            value["channelId"] = message["channel_id"].clone();
            value["guildId"] = message["guild_id"].clone();
        } else if event == "CHANNEL_SELECT" {
            value["channelId"] = message["channelId"].clone();
            value["guildId"] = message["guildId"].clone();
        } else {
            value["message"] = message;
        }
        self.eval(EVENT, Some(value)).map(|_| ())
    }
    pub fn execute(
        &mut self,
        channel: u64,
        message: Option<u64>,
        content: &str,
    ) -> Result<HookResult, String> {
        if !self.started {
            return Err("Session not started".into());
        }
        if content.len() > MAX_TEXT {
            return Err("Input exceeds limit".into());
        }
        // No per-message JS evaluation for plugins without applicable listeners.
        deadline(&self.rt);
        let flags: Json = self.cx.with(|ctx| {
            let raw: String = ctx.eval(FLAGS).map_err(|_| ERROR)?;
            serde_json::from_str(&raw).map_err(|_| ERROR)
        })?;
        if !flags[if message.is_some() { "edit" } else { "send" }]
            .as_bool()
            .unwrap_or(false)
        {
            return Ok(HookResult::Keep);
        }
        let raw=self.eval(CALL,Some(json!({"channel":channel.to_string(),"message":message.map(|x|x.to_string()),"edit":message.is_some(),"content":content})))?;
        if raw.len() > MAX_TEXT * 6 + 100 {
            return Err("Output exceeds limit".into());
        }
        let value: Json = serde_json::from_str(&raw).map_err(|_| ERROR)?;
        match value["kind"].as_str() {
            Some("keep") => Ok(HookResult::Keep),
            Some("cancel") => Ok(HookResult::Cancel),
            Some("replace") => {
                let s = value["content"].as_str().ok_or(ERROR)?;
                if s.len() > MAX_TEXT {
                    return Err("Output exceeds limit".into());
                }
                Ok(HookResult::Replace(s.into()))
            }
            _ => Err(ERROR.into()),
        }
    }
}
pub fn inspect(source: &str, overrides: &str) -> Result<String, String> {
    Session::new(source, overrides, None).map(|s| s.report.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn session(body: &str) -> Session {
        let src=format!("import definePlugin from '@utils/types';export default definePlugin({{name:'Test',{body}}});");
        let mut s = Session::new(&src, "", Some(123)).unwrap();
        s.start().unwrap();
        s
    }
    #[test]
    fn selected_context_stores_and_navigation() {
        let source = "import {UserStore,ChannelStore,GuildStore,SelectedChannelStore,SelectedGuildStore} from '@webpack/common';export default {name:'Stores',n:0,flux:{CHANNEL_SELECT(e){this.n++;this.last=e.channelId}},onBeforeMessageSend(_,m){const c=ChannelStore.getChannel(SelectedChannelStore.getChannelId());const g=GuildStore.getGuild(SelectedGuildStore.getGuildId());m.content=[UserStore.getCurrentUser().username,c.name,g.name,this.n,this.last,typeof ChannelStore.getChannel('unknown')].join(':')}}";
        let mut s = Session::new(source, "", Some(1)).unwrap();
        s.set_context(&json!({"user":{"id":"1","username":"Alice"},"channel":{"id":"2","name":"chat","guild_id":"3"},"guild":{"id":"3","name":"server"}})).unwrap();
        s.start().unwrap();
        s.dispatch("CHANNEL_SELECT", json!({"channelId":"2","guildId":"3"}))
            .unwrap();
        assert_eq!(
            s.execute(2, None, "x"),
            Ok(HookResult::Replace(
                "Alice:chat:server:1:2:undefined".into()
            ))
        );
    }
    #[test]
    fn context_updates_and_copies_are_isolated() {
        let src="import {ChannelStore,SelectedChannelStore} from '@webpack/common';export default {name:'Store',onBeforeMessageSend(_,m){const c=ChannelStore.getChannel(SelectedChannelStore.getChannelId());if(!c){m.content='none';return;}c.name='changed';m.content=ChannelStore.getChannel(c.id).name}}";
        let mut s = Session::new(src, "", Some(1)).unwrap();
        s.start().unwrap();
        s.set_context(&json!({"channel":{"id":"2","name":"original"}}))
            .unwrap();
        assert_eq!(
            s.execute(2, None, "x"),
            Ok(HookResult::Replace("original".into()))
        );
        s.set_context(&json!({})).unwrap();
        assert_eq!(
            s.execute(2, None, "x"),
            Ok(HookResult::Replace("none".into()))
        );
    }
    #[test]
    fn persistent_state() {
        let mut s = session("n:0,onBeforeMessageSend(_,m){m.content=String(++this.n)}");
        for i in 1..=3 {
            assert_eq!(
                s.execute(1, None, "x"),
                Ok(HookResult::Replace(i.to_string()))
            )
        }
    }
    #[test]
    fn lifecycle_and_listeners() {
        let src="import definePlugin from '@utils/types';import {addMessagePreSendListener,removeMessagePreSendListener} from '@api/MessageEvents';const fn=(_,m)=>{m.content+='!'};export default definePlugin({name:'Test',start(){addMessagePreSendListener(fn)},stop(){removeMessagePreSendListener(fn)}})";
        let mut s = Session::new(src, "", Some(1)).unwrap();
        s.start().unwrap();
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("x!".into()))
        );
        s.stop().unwrap();
        assert!(s.execute(1, None, "x").is_err());
        s.start().unwrap();
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("x!".into()))
        );
    }
    #[test]
    fn flux_state() {
        let mut s=session("n:0,flux:{MESSAGE_CREATE(e){if(e.message.content==='ping')this.n++},MESSAGE_UPDATE(){this.n++},MESSAGE_DELETE(){this.n++}},onBeforeMessageSend(_,m){m.content=String(this.n)}");
        for event in ["MESSAGE_CREATE", "MESSAGE_UPDATE", "MESSAGE_DELETE"] {
            s.dispatch(event, json!({"id":"1","channel_id":"2","content":"ping"}))
                .unwrap();
        }
        assert_eq!(s.execute(1, None, "x"), Ok(HookResult::Replace("3".into())));
    }
    #[test]
    fn async_local() {
        let mut s =
            session("async onBeforeMessageSend(_,m){m.content=await Promise.resolve('ok')}");
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("ok".into()))
        );
    }
    #[test]
    fn pending_rejected() {
        let mut s = session("async onBeforeMessageSend(){await new Promise(()=>{})}");
        assert!(s.execute(1, None, "x").is_err());
    }
    #[test]
    fn loops_bounded() {
        let mut s = session("onBeforeMessageSend(){while(true){}}");
        assert!(s.execute(1, None, "x").is_err());
    }
    #[test]
    fn no_unbounded_microtasks() {
        let mut s = session("async onBeforeMessageSend(){while(true){await Promise.resolve()}}");
        assert!(s.execute(1, None, "x").is_err());
    }
    #[test]
    fn account_scope() {
        let src="import definePlugin from '@utils/types';import {UserStore} from '@webpack/common';export default definePlugin({name:'Test',onBeforeMessageSend(_,m){m.content=UserStore.getCurrentUser().id}})";
        for id in [1, u64::MAX] {
            let mut s = Session::new(src, "", Some(id)).unwrap();
            s.start().unwrap();
            assert_eq!(
                s.execute(1, None, "x"),
                Ok(HookResult::Replace(id.to_string()))
            );
        }
    }
    #[test]
    fn deny_unsupported() {
        for code in [
            "import {MessageStore} from '@webpack/common';",
            "import fs from 'node:fs';",
        ] {
            let src = format!("{code}export default {{name:'Test',start(){{}}}};");
            assert!(inspect(&src, "").is_err());
        }
        for x in [
            "patches:[{}]",
            "flux:{VOICE_STATE_UPDATE(){}}",
            "commands:[{}]",
        ] {
            let src = format!("export default {{name:'Test',start(){{}},{x}}};");
            assert!(inspect(&src, "").is_err());
        }
    }
    #[test]
    fn no_host() {
        let mut s=session("onBeforeMessageSend(_,m){m.content=[typeof fetch,typeof process,typeof window,typeof require,typeof setTimeout].join(',')}");
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace(
                "undefined,undefined,undefined,undefined,undefined".into()
            ))
        );
    }
    #[test]
    fn reject_other_fields() {
        let mut s = session("onBeforeMessageSend(_,m){m.tts=true}");
        assert!(s.execute(1, None, "x").is_err());
    }
    #[test]
    fn inspection_does_not_run_start() {
        assert!(inspect(
            "export default {name:'Test',start(){throw Error('start')}}",
            ""
        )
        .is_ok());
    }
}
