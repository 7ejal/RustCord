//! Stateful native compatibility runtime. This is intentionally a narrow,
//! local-only adapter, not a replica of the Discord Webpack/React environment.
use crate::{HookResult, MAX_SOURCE, MAX_TEXT};
use rquickjs::{
    loader::{Loader, Resolver},
    module::Declared,
    Context, Ctx, Error, Module, Object, Promise, Runtime, Value,
};
use serde_json::{json, Value as Json};
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};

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
export const FluxDispatcher=globalThis.__rcFluxDispatcher;
"#;
fn source_for(name: &str) -> Option<&'static str> {
    match name {
        "@api/MessageEvents" => Some(MESSAGE_EVENTS),
        "@webpack/common" => Some(STORES),
        _ => crate::translator::source_for(name),
    }
}
type ModuleMap = BTreeMap<String, String>;
#[derive(Clone)]
struct Api {
    modules: Arc<ModuleMap>,
}

fn valid_module_path(path: &str) -> bool {
    !path.is_empty()
        && path.len() <= 192
        && !path.starts_with('/')
        && path.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
        && (path.ends_with(".js") || path.ends_with(".mjs"))
}
fn resolve_relative(base: &str, name: &str, modules: &ModuleMap) -> Option<String> {
    if !(name.starts_with("./") || name.starts_with("../")) {
        return None;
    }
    let mut parts: Vec<&str> = base.split('/').collect();
    parts.pop();
    for part in name.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            p if !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) =>
            {
                parts.push(p)
            }
            _ => return None,
        }
    }
    let joined = parts.join("/");
    [
        joined.clone(),
        format!("{joined}.mjs"),
        format!("{joined}.js"),
        format!("{joined}/index.mjs"),
        format!("{joined}/index.js"),
    ]
    .into_iter()
    .find(|p| valid_module_path(p) && modules.contains_key(p))
}
fn parse_source(source: &str) -> Result<(String, Arc<ModuleMap>), String> {
    if source.len() > MAX_SOURCE {
        return Err("Source exceeds limit".into());
    }
    if source.trim_start().starts_with('{') {
        let value: Json = serde_json::from_str(source).map_err(|_| "Invalid module bundle JSON")?;
        if value["format"].as_str() != Some("rencord-module-bundle-v1") {
            return Err("Unknown module bundle format".into());
        }
        let entry = value["entry"].as_str().ok_or("Bundle needs an entry")?;
        let files = value["modules"]
            .as_object()
            .ok_or("Bundle needs a modules object")?;
        if files.is_empty() || files.len() > 16 {
            return Err("Bundle supports 1–16 local modules".into());
        }
        let mut modules = ModuleMap::new();
        for (path, text) in files {
            if !valid_module_path(path) {
                return Err("Invalid bundle module path".into());
            }
            let text = text.as_str().ok_or("Module must be JavaScript text")?;
            modules.insert(path.clone(), text.to_owned());
        }
        if !modules.contains_key(entry) {
            return Err("Bundle entry not found".into());
        }
        Ok((entry.to_owned(), Arc::new(modules)))
    } else {
        Ok((
            "local-plugin.mjs".into(),
            Arc::new(BTreeMap::from([(
                "local-plugin.mjs".into(),
                source.to_owned(),
            )])),
        ))
    }
}
impl Resolver for Api {
    fn resolve<'js>(&mut self, _: &Ctx<'js>, base: &str, name: &str) -> rquickjs::Result<String> {
        if source_for(name).is_some() {
            return Ok(name.into());
        }
        resolve_relative(base, name, &self.modules).ok_or_else(|| Error::new_resolving(base, name))
    }
}
impl Loader for Api {
    fn load<'js>(&mut self, cx: &Ctx<'js>, name: &str) -> rquickjs::Result<Module<'js, Declared>> {
        let source = source_for(name)
            .or_else(|| self.modules.get(name).map(String::as_str))
            .ok_or_else(|| Error::new_loading(name))?;
        Module::declare(cx.clone(), name, source)
    }
}
const INIT: &str = "globalThis.__rcSend = new Set(); globalThis.__rcEdit = new Set(); globalThis.__rcContext = {};";
const FLUX_EVENTS: [&str; 4] = [
    "MESSAGE_CREATE",
    "MESSAGE_UPDATE",
    "MESSAGE_DELETE",
    "CHANNEL_SELECT",
];
const FLUX_INIT: &str = r#"(() => {
    const events = globalThis.__rcFluxEvents;
    delete globalThis.__rcFluxEvents;
    const subscriptions = new Map(events.map(type => [type, new Set()]));
    let count = 0;
    globalThis.__rcFluxDispatcher = Object.freeze({
        subscribe(type, callback) {
            const listeners = subscriptions.get(type);
            if (!listeners) throw Error('Unsupported Flux event: ' + String(type));
            if (typeof callback !== 'function') throw TypeError('Flux listener must be a function');
            if (listeners.has(callback)) return;
            if (count >= 32) throw Error('Flux listener limit exceeded');
            listeners.add(callback);
            count++;
        },
        unsubscribe(type, callback) {
            if (subscriptions.get(type)?.delete(callback)) count--;
        }
    });
    globalThis.__rcFluxMask = () => events.reduce((mask, type, index) =>
        subscriptions.get(type).size ? mask | (1 << index) : mask, 0);
    globalThis.__rcClearFlux = () => {
        for (const listeners of subscriptions.values()) listeners.clear();
        count = 0;
    };
    globalThis.__rcEmitFlux = async input => {
        const listeners = [...subscriptions.get(input.type)];
        const plugin = globalThis.__rcPlugin;
        const handler = plugin.flux?.[input.type];
        if (typeof handler === 'function') await handler.call(plugin, input);
        for (const callback of listeners) await callback(input);
        return 'ok';
    };
})()"#;
// Timers are local to one runtime. Host monotonic time is advanced by the
// native UI loop; no sleeping, worker threads, host APIs, or catch-up storms.
const TIMER_INIT: &str = r#"(() => {
    let now=0, nextId=1;
    const timers=new Map();
    function schedule(repeat, callback, delay, args) {
        if(typeof callback!=='function')throw TypeError('Timer callback must be a function');
        if(timers.size>=32)throw Error('Timer limit exceeded');
        const ms=Math.max(50,Math.min(86400000,Math.trunc(Number(delay)||0)));
        const id=nextId++;
        timers.set(id,{due:now+ms,ms,repeat,callback,args});
        return id;
    }
    globalThis.setTimeout=(callback,delay,...args)=>schedule(false,callback,delay,args);
    globalThis.setInterval=(callback,delay,...args)=>schedule(true,callback,delay,args);
    globalThis.clearTimeout=globalThis.clearInterval=id=>{timers.delete(id);};
    globalThis.__rcClock=value=>{now=Math.max(now,value);};
    globalThis.__rcTimerDue=()=>{let due=-1;for(const t of timers.values())if(due<0||t.due<due)due=t.due;return due;};
    globalThis.__rcClearTimers=()=>timers.clear();
    globalThis.__rcPollTimers=async()=>{
        const ready=[...timers.entries()].filter(([,t])=>t.due<=now).sort((a,b)=>a[1].due-b[1].due||a[0]-b[0]).slice(0,4);
        for(const [id,t] of ready){
            if(timers.get(id)!==t)continue;
            if(t.repeat)t.due=now+t.ms;else timers.delete(id);
            await t.callback(...t.args);
        }
        return 'ok';
    };
})()"#;

const VALIDATE: &str = r#"(() => {
    const p=globalThis.__rcPlugin;
    if(!p||typeof p!=='object'||typeof p.name!=='string'||!p.name.trim()||p.name.length>128)throw Error('Invalid plugin');
    for(const k of ['patches','commands','contextMenus','dependencies','renderMessageAccessory','renderChatBarButton','onMessageClick','renderMemberListDecorator','settingsAboutComponent','required','enabledByDefault']){
        if(k in p&&p[k]!=null&&p[k]!==false&&!(Array.isArray(p[k])&&!p[k].length))throw Error('Unsupported '+k);
    }
    for(const k of ['start','stop','onBeforeMessageSend','onBeforeMessageEdit'])if(k in p&&typeof p[k]!=='function')throw Error('Invalid '+k);
    const flux=p.flux??{};
    if(typeof flux!=='object'||Array.isArray(flux))throw Error('Invalid flux');
    for(const v of Object.values(flux))if(typeof v!=='function')throw Error('Invalid Flux handler');
    const report={name:p.name,send:typeof p.onBeforeMessageSend==='function',edit:typeof p.onBeforeMessageEdit==='function',start:typeof p.start==='function',stop:typeof p.stop==='function',flux:Object.keys(flux)};
    if(!report.send&&!report.edit&&!report.start&&!report.flux.length&&!globalThis.__rcSend.size&&!globalThis.__rcEdit.size&&!globalThis.__rcFluxMask())throw Error('No supported hook');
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

fn timer_due(value: f64) -> Option<u64> {
    (value.is_finite() && value >= 0.0 && value <= u64::MAX as f64).then_some(value as u64)
}

pub struct Session {
    // Drop the context before its runtime.
    cx: Context,
    rt: Runtime,
    report: Json,
    started: bool,
    origin: Instant,
    next_timer: Option<u64>,
    flux_mask: u8,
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
        let (entry, modules) = parse_source(source)?;
        let api = Api {
            modules: modules.clone(),
        };
        rt.set_loader(api.clone(), api);
        let end = deadline(&rt);
        let cx = Context::full(&rt).map_err(|_| ERROR)?;
        let (report, next_timer, flux_mask) = cx.with(|ctx| -> Result<_, String> {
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
            let events: Value = ctx
                .json_parse(json!(FLUX_EVENTS).to_string())
                .map_err(err)?;
            ctx.globals().set("__rcFluxEvents", events).map_err(err)?;
            ctx.eval::<(), _>(FLUX_INIT).map_err(err)?;
            ctx.eval::<(), _>(TIMER_INIT).map_err(err)?;
            let (module, p) = Module::declare(
                ctx.clone(),
                entry.as_str(),
                modules.get(&entry).ok_or(ERROR)?.as_str(),
            )
            .map_err(err)?
            .eval()
            .map_err(err)?;
            settle::<()>(&ctx, p, end)?;
            let plugin: Object = module.get("default").map_err(err)?;
            ctx.globals().set("__rcPlugin", plugin).map_err(err)?;
            let raw: String = ctx.eval(VALIDATE).map_err(err)?;
            let report: Json = serde_json::from_str(&raw).map_err(|_| ERROR)?;
            if !report["flux"].as_array().is_some_and(|events| {
                events.iter().all(|event| {
                    event
                        .as_str()
                        .is_some_and(|event| FLUX_EVENTS.contains(&event))
                })
            }) {
                return Err("Unsupported Flux event".into());
            }
            let due = ctx.eval::<f64, _>("__rcTimerDue()").map_err(err)?;
            let flux_mask = ctx.eval::<u8, _>("__rcFluxMask()").map_err(err)?;
            Ok((report, timer_due(due), flux_mask))
        })?;
        Ok(Self {
            cx,
            rt,
            report,
            started: false,
            origin: Instant::now(),
            next_timer,
            flux_mask,
        })
    }
    pub fn report(&self) -> &Json {
        &self.report
    }
    fn elapsed_ms(&self) -> u64 {
        self.origin.elapsed().as_millis().min(u64::MAX as u128) as u64
    }
    fn eval_at(&mut self, code: &str, input: Option<Json>, now: u64) -> Result<String, String> {
        let end = deadline(&self.rt);
        let (result, due, flux_mask) = self.cx.with(|ctx| -> Result<_, String> {
            let err = |_| ERROR.to_string();
            ctx.globals().set("__rcHostNow", now as f64).map_err(err)?;
            ctx.eval::<(), _>("__rcClock(__rcHostNow)").map_err(err)?;
            if let Some(value) = input {
                let v: Value = ctx.json_parse(value.to_string()).map_err(err)?;
                ctx.globals().set("__rcInput", v).map_err(err)?;
            }
            let result = ctx
                .eval::<Promise, _>(code)
                .map_err(err)
                .and_then(|p| settle(&ctx, p, end));
            let _ = ctx.globals().remove("__rcInput");
            let result = result?;
            let due = ctx.eval::<f64, _>("__rcTimerDue()").map_err(err)?;
            let flux_mask = ctx.eval::<u8, _>("__rcFluxMask()").map_err(err)?;
            Ok((result, timer_due(due), flux_mask))
        })?;
        self.next_timer = due;
        self.flux_mask = flux_mask;
        Ok(result)
    }
    fn eval(&mut self, code: &str, input: Option<Json>) -> Result<String, String> {
        let now = self.elapsed_ms();
        self.eval_at(code, input, now)
    }
    fn poll_at(&mut self, now: u64) -> Result<Option<Duration>, String> {
        if !self.started {
            return Ok(None);
        }
        if self.next_timer.is_some_and(|due| due <= now) {
            self.eval_at("__rcPollTimers()", None, now)?;
        }
        Ok(self
            .next_timer
            .map(|due| Duration::from_millis(due.saturating_sub(now).max(10))))
    }
    pub fn poll_timers(&mut self) -> Result<Option<Duration>, String> {
        self.poll_at(self.elapsed_ms())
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
            let result = self.eval(STOP, None);
            deadline(&self.rt);
            let clear = self
                .cx
                .with(|ctx| ctx.eval::<(), _>("__rcClearTimers(); __rcClearFlux();"))
                .map_err(|_| ERROR.to_string());
            self.next_timer = None;
            self.flux_mask = 0;
            result?;
            clear?;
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
        FLUX_EVENTS
            .iter()
            .position(|&kind| kind == event)
            .is_some_and(|index| self.flux_mask & (1 << index) != 0)
            || self.report["flux"]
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
        self.eval("__rcEmitFlux(__rcInput)", Some(value))
            .map(|_| ())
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
    fn dynamic_flux_subscriptions_follow_session_lifecycle() {
        let source = r#"
            import { FluxDispatcher } from "@webpack/common";
            export default {
                name: "Dynamic Flux",
                seen: "",
                start() {
                    const listener = async ({message}) => {
                        await Promise.resolve();
                        this.seen += message.content;
                        FluxDispatcher.unsubscribe("MESSAGE_CREATE", listener);
                    };
                    FluxDispatcher.subscribe("MESSAGE_CREATE", listener);
                    FluxDispatcher.subscribe("MESSAGE_CREATE", listener);
                    FluxDispatcher.subscribe("MESSAGE_UPDATE", ({message}) => {
                        this.seen += message.content;
                    });
                },
                flux: {MESSAGE_CREATE() { this.seen += "!"; }},
                onBeforeMessageSend(_, message) { message.content = this.seen; }
            };
        "#;
        let mut session = Session::new(source, "", None).unwrap();
        assert!(!session.has_event("MESSAGE_UPDATE"));
        session.start().unwrap();
        assert!(session.has_event("MESSAGE_UPDATE"));
        session
            .dispatch("MESSAGE_CREATE", json!({"content":"first"}))
            .unwrap();
        session
            .dispatch("MESSAGE_CREATE", json!({"content":"second"}))
            .unwrap();
        session.stop().unwrap();
        assert!(!session.has_event("MESSAGE_UPDATE"));
        session.start().unwrap();
        session
            .dispatch("MESSAGE_UPDATE", json!({"content":"edit"}))
            .unwrap();
        assert_eq!(
            session.execute(1, None, "x"),
            Ok(HookResult::Replace("!first!edit".into()))
        );
    }

    #[test]
    fn dynamic_flux_rejects_invalid_events_and_excess_listeners() {
        for start in [
            "FluxDispatcher.subscribe('GUILD_CREATE', () => {})",
            "FluxDispatcher.subscribe('MESSAGE_CREATE', null)",
            "for (let i = 0; i < 33; i++) FluxDispatcher.subscribe('MESSAGE_CREATE', () => {})",
        ] {
            let source = format!(
                "import {{FluxDispatcher}} from '@webpack/common'; export default {{name:'Limits',start(){{{start}}}}};"
            );
            let mut session = Session::new(&source, "", None).unwrap();
            assert!(session.start().is_err());
        }
    }
    #[test]
    fn timer_lifecycle_and_repeat_are_bounded() {
        let mut s=session("n:0,start(){this.id=setInterval(()=>this.n++,50);setTimeout(()=>this.n+=10,100)},onBeforeMessageSend(_,m){m.content=String(this.n)}");
        assert!(s.poll_at(49).unwrap().is_some());
        assert_eq!(s.execute(1, None, "x"), Ok(HookResult::Replace("0".into())));
        s.poll_at(100).unwrap();
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("11".into()))
        );
        s.poll_at(10_000).unwrap();
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("12".into()))
        );
        s.stop().unwrap();
        assert_eq!(s.poll_at(20_000).unwrap(), None);
        assert!(s.next_timer.is_none());
    }
    #[test]
    fn cancelled_timers_never_fire_and_limit_rejects() {
        let mut s=session("n:0,start(){const id=setTimeout(()=>this.n++,50);clearTimeout(id)},onBeforeMessageSend(_,m){m.content=String(this.n)}");
        assert_eq!(s.poll_at(100).unwrap(), None);
        assert_eq!(s.execute(1, None, "x"), Ok(HookResult::Replace("0".into())));
        let mut bad = Session::new(
            "export default {name:'Limit',start(){for(let i=0;i<33;i++)setInterval(()=>{},100)}}",
            "",
            Some(1),
        )
        .unwrap();
        assert!(bad.start().is_err());
    }
    #[test]
    fn explicit_module_bundle_resolves_relative_dependencies_only() {
        let bundle=json!({"format":"rencord-module-bundle-v1","entry":"src/main.mjs","modules":{
            "src/main.mjs":"import {prefix} from '../lib/helper.js';export default {name:'Bundle',onBeforeMessageSend(_,m){m.content=prefix+m.content}}",
            "lib/helper.js":"export const prefix='ok:';"
        }}).to_string();
        let mut s = Session::new(&bundle, "", Some(1)).unwrap();
        s.start().unwrap();
        assert_eq!(
            s.execute(1, None, "x"),
            Ok(HookResult::Replace("ok:x".into()))
        );
        let bad=json!({"format":"rencord-module-bundle-v1","entry":"main.mjs","modules":{"main.mjs":"import '../secret.js';export default {name:'Bad',start(){}}","secret.js":"throw Error('no')"}}).to_string();
        assert!(Session::new(&bad, "", Some(1)).is_err());
        let bad=json!({"format":"rencord-module-bundle-v1","entry":"../secret.js","modules":{"../secret.js":"export default {name:'Bad',start(){}}"}}).to_string();
        assert!(Session::new(&bad, "", Some(1)).is_err());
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
                "undefined,undefined,undefined,undefined,function".into()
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
