//! Local TypeScript/TSX compiler: no source execution, subprocesses, network,
//! filesystem module resolution or automatic package installations.
use oxc_allocator::Allocator;
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use std::path::Path;

pub fn compile(source: &str, extension: &str) -> Result<String, String> {
    if source.len() > crate::MAX_SOURCE {
        return Err("Plugin source exceeds 64 KiB".into());
    }
    if matches!(extension, "js" | "mjs" | "json") {
        // The runtime validates JavaScript and the explicit bundle envelope.
        return Ok(source.into());
    }
    let path = match extension {
        "ts" => Path::new("local-plugin.ts"),
        "tsx" => Path::new("local-plugin.tsx"),
        _ => return Err("Expected JS, MJS, TS, TSX or bundle JSON".into()),
    };
    let allocator = Allocator::default();
    let ty = SourceType::from_path(path).map_err(|_| "Unsupported source type")?;
    let parsed = Parser::new(&allocator, source, ty).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(format!(
            "TypeScript syntax errors: {}",
            parsed.diagnostics.len()
        ));
    }
    let mut program = parsed.program;
    let semantic = SemanticBuilder::new()
        .with_excess_capacity(2.0)
        .with_enum_eval(true)
        .build(&program);
    if !semantic.diagnostics.is_empty() {
        return Err(format!(
            "TypeScript semantic errors: {}",
            semantic.diagnostics.len()
        ));
    }
    let scoping = semantic.semantic.into_scoping();
    let options = TransformOptions::default();
    let transformed =
        Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    if !transformed.diagnostics.is_empty() {
        return Err(format!(
            "TypeScript transformation errors: {}",
            transformed.diagnostics.len()
        ));
    }
    let output = Codegen::new().build(&program).code;
    if output.len() > crate::MAX_SOURCE {
        return Err("Compiled JavaScript exceeds 64 KiB".into());
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{session::Session, HookResult};
    #[test]
    fn typescript_compiles_and_runs_in_native_runtime() {
        let source = "import definePlugin from '@utils/types'; interface Msg {content:string}; const enum Kind { N = 7 }; export default definePlugin({name:'Typed',onBeforeMessageSend(_id:string,m:Msg){m.content=String(Kind.N)+m.content}});";
        let js = compile(source, "ts").unwrap();
        let mut s = Session::new(&js, "", Some(1)).unwrap();
        s.start().unwrap();
        assert_eq!(
            s.execute(1, None, "hi"),
            Ok(HookResult::Replace("7hi".into()))
        );
    }
    #[test]
    fn tsx_compiles_but_unimplemented_react_runtime_is_rejected() {
        let source = "export default {name:'JSX',start(){ const component=<div>Hi</div>; void component; }};";
        let js = compile(source, "tsx").unwrap();
        assert!(!js.contains("<div>"));
        assert!(js.contains("jsx"));
        assert!(
            Session::new(&js, "", Some(1)).is_err(),
            "compiler success must not imply React parity"
        );
    }
    #[test]
    fn compiler_does_not_execute_source() {
        let js = compile(
            "throw new Error('not executed'); export default {name:'Test',start(){}}",
            "ts",
        )
        .unwrap();
        assert!(js.contains("not executed"));
    }
    #[test]
    fn invalid_syntax_and_oversized_source_are_rejected() {
        assert!(compile("const x: = ", "ts").is_err());
        assert!(compile(&" ".repeat(65537), "tsx").is_err());
        assert!(compile("export default {}", "exe").is_err());
    }
}
