
use serde::Serialize;
use wasm_bindgen::prelude::*;

const ENGINE_VERSION: &str = "MoonVeil 0.1.0";
const MAX_SOURCE_SIZE: usize = 1024 * 1024;

// ============================================
// RESPONSE STRUCTURES
// ============================================

#[derive(Serialize)]
struct AnalysisSuccess {
    ok: bool,
    engine: &'static str,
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
    errors: Vec<String>,
}

#[derive(Serialize)]
struct EngineInfo {
    name: &'static str,
    version: &'static str,
    language: &'static str,
    runtime: &'static str,
    parser: &'static str,
}

// ============================================
// JSON HELPERS
// ============================================

fn encode_json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| {
        r#"{"ok":false,"error":"JSON serialization failed"}"#.to_string()
    })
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
    encode_json(&EngineInfo {
        name: "MoonVeil",
        version: ENGINE_VERSION,
        language: "Luau",
        runtime: "WebAssembly",
        parser: "Full Moon",
    })
}

// ============================================
// LUAU PARSER
// ============================================

fn parse_source(
    source: &str,
) -> Result<full_moon::ast::Ast, Vec<String>> {
    match full_moon::parse(source) {
        Ok(ast) => Ok(ast),

        Err(errors) => {
            let messages = errors
                .into_iter()
                .map(|error| error.error_message().to_string())
                .collect();

            Err(messages)
        }
    }
}

// ============================================
// SOURCE VALIDATION
// ============================================

#[wasm_bindgen]
pub fn validate_luau(source: &str) -> bool {
    if source.len() > MAX_SOURCE_SIZE {
        return false;
    }

    parse_source(source).is_ok()
}

// ============================================
// AST ANALYSIS
// ============================================

#[wasm_bindgen]
pub fn analyze_luau(source: &str) -> String {
    if source.len() > MAX_SOURCE_SIZE {
        return encode_json(&AnalysisFailure {
            ok: false,
            engine: ENGINE_VERSION,
            errors: vec![
                "Source exceeds the 1 MB size limit".to_string()
            ],
        });
    }

    let ast = match parse_source(source) {
        Ok(ast) => ast,

        Err(errors) => {
            return encode_json(&AnalysisFailure {
                ok: false,
                engine: ENGINE_VERSION,
                errors,
            });
        }
    };

    let statement_count = ast.nodes().stmts().count();

    let regenerated_source = ast.to_string();

    let result = AnalysisSuccess {
        ok: true,
        engine: ENGINE_VERSION,
        parser: "Full Moon",
        source_bytes: source.len(),
        top_level_statements: statement_count,
        ast_valid: true,
        roundtrip_matches: regenerated_source == source,
    };

    encode_json(&result)
}

// ============================================
// LOSSLESS AST ROUNDTRIP
// ============================================

#[wasm_bindgen]
pub fn roundtrip_luau(source: &str) -> Result<String, JsValue> {
    if source.len() > MAX_SOURCE_SIZE {
        return Err(JsValue::from_str(
            "Source exceeds the 1 MB size limit"
        ));
    }

    let ast = parse_source(source).map_err(|errors| {
        JsValue::from_str(&errors.join("\n"))
    })?;

    Ok(ast.to_string())
}

// ============================================
// BASIC ENGINE TESTS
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

        let result = parse_source(source);

        assert!(result.is_ok());
    }

    #[test]
    fn rejects_invalid_source() {
        let source = "local value =";

        assert!(parse_source(source).is_err());
    }

    #[test]
    fn preserves_source_after_roundtrip() {
        let source = "-- test\nlocal value = 123\nprint(value)\n";

        let ast = parse_source(source).unwrap();

        assert_eq!(ast.to_string(), source);
    }

    #[test]
    fn counts_top_level_statements() {
        let source = "local a = 1\nlocal b = 2\nprint(a + b)";

        let ast = parse_source(source).unwrap();

        assert_eq!(ast.nodes().stmts().count(), 3);
    }
}
