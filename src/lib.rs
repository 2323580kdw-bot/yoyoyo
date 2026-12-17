
pub mod scope;
pub mod scope_visitor;

pub use scope_visitor::ScopeVisitor;

pub use scope::{
    Reference,
    ReferenceId,
    ReferenceKind,
    RenameSuggestion,
    Scope,
    ScopeError,
    ScopeGraph,
    ScopeId,
    ScopeKind,
    SourceSpan,
    Symbol,
    SymbolId,
    SymbolKind,
};

use serde::Serialize;
use wasm_bindgen::prelude::*;

use full_moon::ast::Ast;

// ============================================
// ENGINE CONFIGURATION
// ============================================

const ENGINE_NAME: &str = "MoonVeil";
const ENGINE_VERSION: &str = "0.1.0";
const PARSER_NAME: &str = "Full Moon";

const MAX_SOURCE_SIZE: usize = 1024 * 1024;

// ============================================
// RESPONSE TYPES
// ============================================

#[derive(Serialize)]
struct EngineInfo {
    name: &'static str,
    version: &'static str,
    language: &'static str,
    runtime: &'static str,
    parser: &'static str,
}

#[derive(Serialize)]
struct AnalysisSuccess {
    ok: bool,
    engine: &'static str,
    version: &'static str,
    parser: &'static str,

    source_bytes: usize,
    top_level_statements: usize,

    ast_valid: bool,
    roundtrip_matches: bool,
}

#[derive(Serialize)]
struct AnalysisFailure {
    ok: bool,
    engine: &'static str,
    version: &'static str,
    errors: Vec<String>,
}

// ============================================
// JSON SERIALIZATION
// ============================================

fn to_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| {
        String::from(
            r#"{"ok":false,"error":"JSON serialization failed"}"#
        )
    })
}

// ============================================
// SOURCE VALIDATION
// ============================================

fn validate_source_size(source: &str) -> Result<(), String> {
    if source.len() > MAX_SOURCE_SIZE {
        return Err(
            "Source exceeds the 1 MB size limit".to_string()
        );
    }

    Ok(())
}

// ============================================
// FULL MOON PARSER
// ============================================

fn parse_source(source: &str) -> Result<Ast, Vec<String>> {
    if let Err(error) = validate_source_size(source) {
        return Err(vec![error]);
    }

    match full_moon::parse(source) {
        Ok(ast) => Ok(ast),

        Err(errors) => {
            let messages = errors
                .into_iter()
                .map(|error| error.to_string())
                .collect();

            Err(messages)
        }
    }
}

// ============================================
// ENGINE INFORMATION
// ============================================

#[wasm_bindgen]
pub fn engine_version() -> String {
    ENGINE_VERSION.to_string()
}

#[wasm_bindgen]
pub fn engine_info() -> String {
    let info = EngineInfo {
        name: ENGINE_NAME,
        version: ENGINE_VERSION,
        language: "Luau",
        runtime: "WebAssembly",
        parser: PARSER_NAME,
    };

    to_json(&info)
}

// ============================================
// LUAU VALIDATION
// ============================================

#[wasm_bindgen]
pub fn validate_luau(source: &str) -> bool {
    parse_source(source).is_ok()
}

// ============================================
// AST ANALYSIS
// ============================================

#[wasm_bindgen]
pub fn analyze_luau(source: &str) -> String {
    let ast = match parse_source(source) {
        Ok(ast) => ast,

        Err(errors) => {
            return to_json(&AnalysisFailure {
                ok: false,
                engine: ENGINE_NAME,
                version: ENGINE_VERSION,
                errors,
            });
        }
    };

    let statement_count = ast.nodes().stmts().count();

    let regenerated_source = ast.to_string();

    let result = AnalysisSuccess {
        ok: true,
        engine: ENGINE_NAME,
        version: ENGINE_VERSION,
        parser: PARSER_NAME,

        source_bytes: source.len(),
        top_level_statements: statement_count,

        ast_valid: true,
        roundtrip_matches: regenerated_source == source,
    };

    to_json(&result)
}

// ============================================
// AST DEBUG OUTPUT
// ============================================

#[wasm_bindgen]
pub fn dump_ast(source: &str) -> Result<String, JsValue> {
    let ast = parse_source(source)
        .map_err(|errors| {
            JsValue::from_str(&errors.join("\n"))
        })?;

    Ok(format!("{:#?}", ast))
}

// ============================================
// LOSSLESS SOURCE ROUNDTRIP
// ============================================

#[wasm_bindgen]
pub fn roundtrip_luau(
    source: &str,
) -> Result<String, JsValue> {
    let ast = parse_source(source)
        .map_err(|errors| {
            JsValue::from_str(&errors.join("\n"))
        })?;

    Ok(ast.to_string())
}

// ============================================
// SCOPE GRAPH INITIALIZATION
// ============================================

pub fn create_scope_graph() -> ScopeGraph {
    ScopeGraph::new()
}

// ============================================
// SCOPE GRAPH STATISTICS
// ============================================

#[derive(Serialize)]
struct ScopeStatistics {
    scopes: usize,
    symbols: usize,
    references: usize,
    upvalues: usize,
    unresolved: usize,
}

pub fn scope_statistics(
    graph: &ScopeGraph,
) -> String {
    let stats = ScopeStatistics {
        scopes: graph.scope_count(),
        symbols: graph.symbol_count(),
        references: graph.reference_count(),
        upvalues: graph.upvalue_count(),
        unresolved: graph.unresolved_count(),
    };

    to_json(&stats)
}

// ============================================
// ENGINE TESTS
// ============================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_luau() {
        let source = r#"
            local message: string = "Hello"
            print(message)
        "#;

        assert!(parse_source(source).is_ok());
    }

    #[test]
    fn rejects_invalid_source() {
        let source = "local value =";

        assert!(parse_source(source).is_err());
    }

    #[test]
    fn preserves_source_roundtrip() {
        let source =
            "-- MoonVeil test\nlocal value = 123\nprint(value)\n";

        let ast = parse_source(source).unwrap();

        assert_eq!(ast.to_string(), source);
    }

    #[test]
    fn counts_top_level_statements() {
        let source =
            "local a = 1\nlocal b = 2\nprint(a + b)";

        let ast = parse_source(source).unwrap();

        assert_eq!(ast.nodes().stmts().count(), 3);
    }

    #[test]
    fn initializes_scope_graph() {
        let graph = create_scope_graph();

        assert_eq!(graph.scope_count(), 1);
        assert_eq!(graph.symbol_count(), 0);
    }

    #[test]
    fn scope_graph_supports_declarations() {
        let mut graph = create_scope_graph();

        let result = graph.declare(
            "player",
            SymbolKind::Local,
            SourceSpan::new(0, 6),
            6,
        );

        assert!(result.is_ok());
        assert_eq!(graph.symbol_count(), 1);
    }

    #[test]
    fn engine_information_is_available() {
        assert_eq!(engine_version(), ENGINE_VERSION);

        let info = engine_info();

        assert!(info.contains("MoonVeil"));
        assert!(info.contains("Full Moon"));
    }

    #[test]
    fn rejects_oversized_source() {
        let source = "a".repeat(MAX_SOURCE_SIZE + 1);

        assert!(parse_source(&source).is_err());
    }
}
