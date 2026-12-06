//! Native translation of the synchronous, content-only Vencord hook subset.
//! Modules are resolved from an explicit in-memory allowlist, never disk or network.
use super::{HookResult, MAX_SOURCE, MAX_TEXT};
use rquickjs::{
    loader::{Loader, Resolver},
    module::Declared,
    Context, Ctx, Error, Module, Object, Runtime, Value,
};
use serde_json::json;
use std::time::{Duration, Instant};

const TYPES: &str = r#"
export default function definePlugin(p) { return p; }
export { definePlugin };
export const OptionType = Object.freeze({STRING:0, NUMBER:1, BIGINT:2, BOOLEAN:3, SELECT:4, SLIDER:5, COMPONENT:6, CUSTOM:7});
"#;
const SETTINGS: &str = r#"
export function definePluginSettings(defs) {
    const store = {};
    for (const [key, def] of Object.entries(defs)) {
        if (![0,1,3,4,5].includes(def.type) || 'onChange' in def || 'disabled' in def)
            throw Error('Unsupported settings definition');
        store[key] = Object.hasOwn(globalThis.__rcOverrides, key) ? globalThis.__rcOverrides[key] : def.default;
    }
    return {store:Object.freeze(store)};
}
"#;
struct Api;
pub(crate) fn source_for(name: &str) -> Option<&'static str> {
    match name {
        "@utils/types" => Some(TYPES),
        "@api/Settings" => Some(SETTINGS),
        _ => None,
    }
}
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
    fn load<'js>(&mut self, ctx: &Ctx<'js>, name: &str) -> rquickjs::Result<Module<'js, Declared>> {
        Module::declare(
            ctx.clone(),
            name,
            source_for(name).ok_or_else(|| Error::new_loading(name))?,
        )
    }
}
const VALIDATE: &str = r#"(() => {
    const p = globalThis.__rcPlugin;
    if (!p || typeof p !== 'object' || typeof p.name !== 'string' || !p.name.trim()) throw Error('Plugin name required');
    for (const key of ['patches','flux','commands','contextMenus','dependencies','start','stop','renderMessageAccessory','renderChatBarButton','onMessageClick','renderMemberListDecorator','settingsAboutComponent','required','enabledByDefault']) {
        if (key in p && p[key] != null && p[key] !== false && !(Array.isArray(p[key]) && !p[key].length)) throw Error('Unsupported native plugin API: '+key);
    }
    const send = typeof p.onBeforeMessageSend === 'function', edit = typeof p.onBeforeMessageEdit === 'function';
    if (!send && !edit) throw Error('No supported message hooks');
    return JSON.stringify({name:p.name,send,edit});
})()"#;
const CALL: &str = r#"(() => {
    const p = globalThis.__rcPlugin, input = globalThis.__rcInput;
    const msg = {content:input.content};
    const hook = input.edit ? p.onBeforeMessageEdit : p.onBeforeMessageSend;
    if (typeof hook !== 'function') return JSON.stringify({kind:'keep'});
    // Deliberately no fabricated send options, channel objects, attachments or Discord stores.
    const result = input.edit ? hook.call(p,input.channel,input.message,msg) : hook.call(p,input.channel,msg,undefined,undefined);
    if (result && typeof result.then === 'function') throw Error('Async hooks unsupported');
    if (result !== undefined && (typeof result !== 'object' || result === null || typeof result.cancel !== 'boolean')) throw Error('Unsupported hook result');
    if (result?.cancel) return JSON.stringify({kind:'cancel'});
    if (Object.keys(msg).some(k => k !== 'content') || typeof msg.content !== 'string') throw Error('Only message content can be changed');
    return JSON.stringify(msg.content === input.content ? {kind:'keep'} : {kind:'replace',content:msg.content});
})()"#;

fn run(source: &str, overrides: &str, input: Option<serde_json::Value>) -> Result<String, String> {
    if source.len() > MAX_SOURCE || overrides.len() > MAX_TEXT {
        return Err("Source or settings too large".into());
    }
    let overrides: serde_json::Value = serde_json::from_str(if overrides.trim().is_empty() {
        "{}"
    } else {
        overrides
    })
    .map_err(|_| "Settings must be a JSON object")?;
    if !overrides.is_object() {
        return Err("Settings must be a JSON object".into());
    }
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(16 * 1024 * 1024);
    rt.set_max_stack_size(256 * 1024);
    let deadline = Instant::now() + Duration::from_millis(25);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    rt.set_loader(Api, Api);
    let cx = Context::full(&rt).map_err(|e| e.to_string())?;
    cx.with(|ctx| -> Result<String,String> {
        let err = |_| "Plugin rejected: unsupported import, invalid JavaScript, unsupported API or resource limit".to_string();
        let settings: Value=ctx.json_parse(serde_json::to_string(&overrides).unwrap()).map_err(err)?;
        ctx.globals().set("__rcOverrides",settings).map_err(err)?;
        let (module,promise)=Module::declare(ctx.clone(),"local-plugin.mjs",source).map_err(err)?.eval().map_err(err)?;
        promise.result::<()>().ok_or("Async module evaluation is unsupported")?.map_err(err)?;
        let plugin:Object=module.get("default").map_err(err)?;
        ctx.globals().set("__rcPlugin",plugin).map_err(err)?;
        let report:String=ctx.eval(VALIDATE).map_err(err)?;
        if let Some(input)=input {
            let v:Value=ctx.json_parse(serde_json::to_string(&input).unwrap()).map_err(err)?;
            ctx.globals().set("__rcInput",v).map_err(err)?;
            ctx.eval(CALL).map_err(err)
        } else { Ok(report) }
    })
}
pub fn inspect(source: &str, overrides: &str) -> Result<String, String> {
    run(source, overrides, None)
}
pub fn execute(
    source: &str,
    overrides: &str,
    channel: u64,
    message: Option<u64>,
    content: &str,
) -> Result<HookResult, String> {
    if content.len() > MAX_TEXT {
        return Err("Input exceeds limit".into());
    }
    let raw = run(
        source,
        overrides,
        Some(
            json!({"channel":channel.to_string(),"message":message.map(|x|x.to_string()),"edit":message.is_some(),"content":content}),
        ),
    )?;
    if raw.len() > MAX_TEXT * 6 + 100 {
        return Err("Output exceeds limit".into());
    }
    let value: serde_json::Value = serde_json::from_str(&raw).map_err(|_| "Invalid output")?;
    match value["kind"].as_str() {
        Some("keep") => Ok(HookResult::Keep),
        Some("cancel") => Ok(HookResult::Cancel),
        Some("replace") => {
            let s = value["content"].as_str().ok_or("Invalid content")?;
            if s.len() > MAX_TEXT {
                return Err("Output exceeds limit".into());
            }
            Ok(HookResult::Replace(s.into()))
        }
        _ => Err("Invalid outcome".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const HEADER: &str = "import definePlugin from '@utils/types';";
    fn plugin(body: &str) -> String {
        format!("{HEADER} export default definePlugin({{name:'Test',{body}}});")
    }
    #[test]
    fn send_mutation() {
        assert_eq!(
            execute(
                &plugin(
                    "onBeforeMessageSend(cid,msg){msg.content=cid+':'+msg.content.toUpperCase()}"
                ),
                "",
                123,
                None,
                "hi"
            ),
            Ok(HookResult::Replace("123:HI".into()))
        );
    }
    #[test]
    fn edit_id() {
        assert_eq!(
            execute(
                &plugin("onBeforeMessageEdit(cid,id,msg){msg.content=cid+'/'+id}"),
                "",
                u64::MAX,
                Some(u64::MAX - 1),
                "x"
            ),
            Ok(HookResult::Replace(
                "18446744073709551615/18446744073709551614".into()
            ))
        );
    }
    #[test]
    fn cancel() {
        assert_eq!(
            execute(
                &plugin("onBeforeMessageSend(){return {cancel:true}}"),
                "",
                1,
                None,
                "hi"
            ),
            Ok(HookResult::Cancel)
        );
    }
    #[test]
    fn missing_hook() {
        assert_eq!(
            execute(&plugin("onBeforeMessageSend(){}"), "", 1, Some(2), "hi"),
            Ok(HookResult::Keep)
        );
    }
    #[test]
    fn settings() {
        let p="import definePlugin,{OptionType} from '@utils/types'; import {definePluginSettings} from '@api/Settings'; const settings=definePluginSettings({prefix:{type:OptionType.STRING,default:'a'}}); export default definePlugin({name:'Test',onBeforeMessageSend(_,m){m.content=settings.store.prefix+m.content}})";
        assert_eq!(
            execute(p, r#"{"prefix":"b"}"#, 1, None, "hi"),
            Ok(HookResult::Replace("bhi".into()))
        );
    }
    #[test]
    fn unsupported_imports() {
        for m in [
            "@webpack/common",
            "node:fs",
            "./local",
            "https://example.org/a.js",
        ] {
            let s = format!("import x from '{m}'; {}", plugin("onBeforeMessageSend(){}"));
            assert!(inspect(&s, "").is_err());
        }
    }
    #[test]
    fn unsupported_patches() {
        assert!(inspect(&plugin("patches:[{}],onBeforeMessageSend(){}"), "").is_err());
    }
    #[test]
    fn lifecycle_rejected() {
        assert!(inspect(&plugin("start(){},onBeforeMessageSend(){}"), "").is_err());
    }
    #[test]
    fn async_rejected() {
        assert!(execute(&plugin("async onBeforeMessageSend(){}"), "", 1, None, "hi").is_err());
    }
    #[test]
    fn host_absent() {
        assert_eq!(execute(&plugin("onBeforeMessageSend(_,m){m.content=[typeof fetch,typeof process,typeof window,typeof require].join(',')}"),"",1,None,"hi"),Ok(HookResult::Replace("undefined,undefined,undefined,undefined".into())));
    }
    #[test]
    fn timeout() {
        assert!(execute(
            &plugin("onBeforeMessageSend(){while(true){}}"),
            "",
            1,
            None,
            "hi"
        )
        .is_err());
    }
    #[test]
    fn no_other_mutations() {
        assert!(execute(
            &plugin("onBeforeMessageSend(_,m){m.tts=true}"),
            "",
            1,
            None,
            "hi"
        )
        .is_err());
    }
    #[test]
    fn settings_validation() {
        assert!(inspect(&plugin("onBeforeMessageSend(){}"), "[]").is_err());
    }
    #[test]
    fn reports_supported_hooks() {
        let s = inspect(&plugin("onBeforeMessageSend(){}"), "").unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&s).unwrap()["send"],
            true
        );
    }
}
