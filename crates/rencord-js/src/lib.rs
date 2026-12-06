//! Minimal opt-in native JavaScript adapter. No filesystem, network, IPC,
//! token, DOM, module loader or arbitrary native capability is exported.
pub mod catalog;
pub mod translator;
pub mod session;
pub mod compiler;

use rquickjs::{Context, Runtime};
use serde_json::Value;
use std::time::{Duration, Instant};

const MAX_SOURCE: usize = 64 * 1024;
const MAX_TEXT: usize = 32 * 1024;
const PRELUDE: &str = r#"
const definePlugin = x => x;
const definePluginSettings = x => ({store:Object.fromEntries(Object.entries(x).map(([k,v])=>[k,v.default]))});
const OptionType = Object.freeze({STRING:0, NUMBER:1, BOOLEAN:2, SELECT:3, SLIDER:4});
"#;

#[derive(Debug, PartialEq, Eq)]
pub enum HookResult {
    Keep,
    Cancel,
    Replace(String),
}

/// A fresh context per hook prevents cross-account state and stale JS objects.
/// Plugins are synchronous; no timers or asynchronous work is executed.
pub fn execute(source: &str, hook: &str, input: &str) -> Result<HookResult, String> {
    if source.len() > MAX_SOURCE || input.len() > MAX_TEXT {
        return Err("Plugin source or input exceeds limit".into());
    }
    if !matches!(hook, "beforeSend" | "beforeEdit") {
        return Err("Unsupported hook".into());
    }
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(16 * 1024 * 1024);
    rt.set_max_stack_size(256 * 1024);
    let deadline = Instant::now() + Duration::from_millis(25);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    let cx = Context::full(&rt).map_err(|e| e.to_string())?;
    let result = cx
        .with(|ctx| -> Result<String, rquickjs::Error> {
            // Input is JSON-encoded as data rather than interpolated as JS code.
            let data = serde_json::to_string(input).expect("string serialization");
            let hook = serde_json::to_string(hook).expect("string serialization");
            let code = format!(
                r#"{PRELUDE}
(() => {{
    const plugin = ({source});
    const handler = plugin[{hook}];
    if (typeof handler !== "function") return '{{"kind":"keep"}}';
    const output = handler.call(plugin, Object.freeze({{content:{data}}}));
    if (output === false) return '{{"kind":"cancel"}}';
    if (output === undefined || output === true) return '{{"kind":"keep"}}';
    if (typeof output === "string") return JSON.stringify({{kind:"replace",content:output}});
    throw new TypeError("Unsupported hook return type");
}})()
"#
            );
            ctx.eval::<String, _>(code)
        })
        .map_err(|_| {
            "JavaScript plugin failed, exceeded a resource limit, or uses an unsupported API"
                .to_string()
        })?;
    if result.len() > MAX_TEXT * 6 + 100 {
        return Err("Plugin output exceeds limit".into());
    }
    let value: Value = serde_json::from_str(&result).map_err(|_| "Invalid plugin output")?;
    match value["kind"].as_str() {
        Some("keep") => Ok(HookResult::Keep),
        Some("cancel") => Ok(HookResult::Cancel),
        Some("replace") => {
            let content = value["content"].as_str().ok_or("Invalid replacement")?;
            if content.len() > MAX_TEXT {
                return Err("Plugin output exceeds limit".into());
            }
            Ok(HookResult::Replace(content.into()))
        }
        _ => Err("Invalid hook outcome".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transforms() {
        assert_eq!(
            execute(
                "definePlugin({beforeSend:m=>m.content.toUpperCase()})",
                "beforeSend",
                "hello"
            ),
            Ok(HookResult::Replace("HELLO".into()))
        );
    }
    #[test]
    fn cancel() {
        assert_eq!(
            execute("definePlugin({beforeSend:()=>false})", "beforeSend", "x"),
            Ok(HookResult::Cancel)
        );
    }
    #[test]
    fn absent_hook() {
        assert_eq!(
            execute("definePlugin({})", "beforeEdit", "x"),
            Ok(HookResult::Keep)
        );
    }
    #[test]
    fn invalid_hook() {
        assert!(execute("definePlugin({})", "bad", "x").is_err());
    }
    #[test]
    fn isolates_input() {
        let input = r#""); throw Error('escaped'); //"#;
        assert_eq!(
            execute(
                "definePlugin({beforeSend:m=>m.content})",
                "beforeSend",
                input
            ),
            Ok(HookResult::Replace(input.into()))
        );
    }
    #[test]
    fn no_host_api() {
        assert_eq!(execute("definePlugin({beforeSend:()=>[typeof fetch,typeof require,typeof process,typeof window,typeof ipc].join(',')})","beforeSend",""),Ok(HookResult::Replace("undefined,undefined,undefined,undefined,undefined".into())));
    }
    #[test]
    fn loop_interrupt() {
        assert!(execute(
            "definePlugin({beforeSend:()=>{while(true){}}})",
            "beforeSend",
            "x"
        )
        .is_err());
    }
    #[test]
    fn reject_async() {
        assert!(execute(
            "definePlugin({beforeSend:async()=> 'x'})",
            "beforeSend",
            "x"
        )
        .is_err());
    }
    #[test]
    fn output_bound() {
        assert!(execute(
            "definePlugin({beforeSend:()=> 'x'.repeat(50000)})",
            "beforeSend",
            "x"
        )
        .is_err());
    }
    #[test]
    fn source_bound() {
        assert!(execute(&" ".repeat(MAX_SOURCE + 1), "beforeSend", "x").is_err());
    }
    #[test]
    fn throws() {
        assert!(execute(
            "definePlugin({beforeSend:()=>{throw Error('x')}})",
            "beforeSend",
            "x"
        )
        .is_err());
    }
    #[test]
    fn fresh_state() {
        let source = "(()=>{let n=0;return definePlugin({beforeSend:()=>String(++n)})})()";
        for _ in 0..2 {
            assert_eq!(
                execute(source, "beforeSend", "x"),
                Ok(HookResult::Replace("1".into()))
            );
        }
    }
}
