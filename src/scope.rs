
use serde::Serialize;
use std::collections::HashMap;

pub type ScopeId = usize;
pub type SymbolId = usize;
pub type ReferenceId = usize;

// ============================================
// SOURCE POSITIONS
// ============================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

impl SourceSpan {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

// ============================================
// SCOPE TYPES
// ============================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeKind {
    Chunk,
    Function,
    Block,
    Loop,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Local,
    Parameter,
    LoopVariable,
    LocalFunction,
    Const,
    GenericParameter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferenceKind {
    Read,
    Write,
    ReadWrite,
    TypeReference,
}

// ============================================
// SCOPE STRUCTURE
// ============================================

#[derive(Debug, Clone, Serialize)]
pub struct Scope {
    pub id: ScopeId,
    pub parent: Option<ScopeId>,
    pub kind: ScopeKind,
    pub function_depth: usize,
    pub start: usize,
    pub end: Option<usize>,
    pub children: Vec<ScopeId>,
    pub symbols: HashMap<String, Vec<SymbolId>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Symbol {
    pub id: SymbolId,
    pub name: String,
    pub kind: SymbolKind,
    pub scope_id: ScopeId,
    pub declaration: SourceSpan,
    pub visible_from: usize,
    pub function_depth: usize,
    pub references: Vec<ReferenceId>,
    pub suggested_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reference {
    pub id: ReferenceId,
    pub name: String,
    pub scope_id: ScopeId,
    pub position: SourceSpan,
    pub kind: ReferenceKind,
    pub resolved: Option<SymbolId>,
    pub is_upvalue: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct RenameSuggestion {
    pub symbol_id: SymbolId,
    pub original: String,
    pub replacement: String,
}

// ============================================
// ERRORS
// ============================================

#[derive(Debug, Clone)]
pub struct ScopeError {
    pub message: String,
}

impl std::fmt::Display for ScopeError {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ScopeError {}

// ============================================
// SCOPE GRAPH
// ============================================

#[derive(Debug, Clone, Serialize)]
pub struct ScopeGraph {
    pub scopes: Vec<Scope>,
    pub symbols: Vec<Symbol>,
    pub references: Vec<Reference>,

    #[serde(skip)]
    stack: Vec<ScopeId>,
}

impl ScopeGraph {
    // ========================================
    // INITIALIZATION
    // ========================================

    pub fn new() -> Self {
        let root = Scope {
            id: 0,
            parent: None,
            kind: ScopeKind::Chunk,
            function_depth: 0,
            start: 0,
            end: None,
            children: Vec::new(),
            symbols: HashMap::new(),
        };

        Self {
            scopes: vec![root],
            symbols: Vec::new(),
            references: Vec::new(),
            stack: vec![0],
        }
    }

    pub fn current_scope(&self) -> ScopeId {
        *self.stack.last().unwrap_or(&0)
    }

    // ========================================
    // ENTER SCOPE
    // ========================================

    pub fn enter_scope(
        &mut self,
        kind: ScopeKind,
        start: usize,
    ) -> ScopeId {
        let parent_id = self.current_scope();

        let parent_depth =
            self.scopes[parent_id].function_depth;

        let function_depth =
            parent_depth + usize::from(kind == ScopeKind::Function);

        let id = self.scopes.len();

        let scope = Scope {
            id,
            parent: Some(parent_id),
            kind,
            function_depth,
            start,
            end: None,
            children: Vec::new(),
            symbols: HashMap::new(),
        };

        self.scopes[parent_id].children.push(id);
        self.scopes.push(scope);
        self.stack.push(id);

        id
    }

    // ========================================
    // EXIT SCOPE
    // ========================================

    pub fn leave_scope(
        &mut self,
        end: usize,
    ) -> Result<ScopeId, ScopeError> {
        if self.stack.len() <= 1 {
            return Err(ScopeError {
                message: "Cannot exit root scope".into(),
            });
        }

        let id = self.stack.pop().unwrap();

        if end < self.scopes[id].start {
            self.stack.push(id);

            return Err(ScopeError {
                message: "Invalid scope end position".into(),
            });
        }

        self.scopes[id].end = Some(end);

        Ok(id)
    }

    // ========================================
    // DECLARE SYMBOL
    // ========================================

    pub fn declare(
        &mut self,
        name: impl Into<String>,
        kind: SymbolKind,
        declaration: SourceSpan,
        visible_from: usize,
    ) -> Result<SymbolId, ScopeError> {
        let name = name.into();

        if name.is_empty() {
            return Err(ScopeError {
                message: "Empty symbol name".into(),
            });
        }

        if visible_from < declaration.start {
            return Err(ScopeError {
                message: "Symbol cannot be visible before declaration".into(),
            });
        }

        let scope_id = self.current_scope();
        let id = self.symbols.len();

        let symbol = Symbol {
            id,
            name: name.clone(),
            kind,
            scope_id,
            declaration,
            visible_from,
            function_depth: self.scopes[scope_id].function_depth,
            references: Vec::new(),
            suggested_name: None,
        };

        self.symbols.push(symbol);

        self.scopes[scope_id]
            .symbols
            .entry(name)
            .or_default()
            .push(id);

        Ok(id)
    }

    // ========================================
    // SYMBOL LOOKUP
    // ========================================

    pub fn resolve(
        &self,
        name: &str,
        position: usize,
    ) -> Option<SymbolId> {
        let mut current = Some(self.current_scope());

        while let Some(scope_id) = current {
            let scope = &self.scopes[scope_id];

            if let Some(candidates) = scope.symbols.get(name) {
                let found = candidates
                    .iter()
                    .rev()
                    .find(|&&id| {
                        self.symbols[id].visible_from <= position
                    });

                if let Some(&id) = found {
                    return Some(id);
                }
            }

            current = scope.parent;
        }

        None
    }

    // ========================================
    // REFERENCE RESOLUTION
    // ========================================

    pub fn record_reference(
        &mut self,
        name: impl Into<String>,
        position: SourceSpan,
        kind: ReferenceKind,
    ) -> ReferenceId {
        let name = name.into();
        let scope_id = self.current_scope();

        let resolved = self.resolve(
            &name,
            position.start,
        );

        let current_depth =
            self.scopes[scope_id].function_depth;

        let is_upvalue = resolved
            .map(|id| {
                self.symbols[id].function_depth < current_depth
            })
            .unwrap_or(false);

        let id = self.references.len();

        let reference = Reference {
            id,
            name,
            scope_id,
            position,
            kind,
            resolved,
            is_upvalue,
        };

        if let Some(symbol_id) = resolved {
            self.symbols[symbol_id]
                .references
                .push(id);
        }

        self.references.push(reference);

        id
    }

    // ========================================
    // RENAME PLANNING
    // ========================================

    pub fn suggest_renames(
        &mut self,
        prefix: &str,
    ) -> Vec<RenameSuggestion> {
        const KEYWORDS: &[&str] = &[
            "and", "break", "continue", "do", "else",
            "elseif", "end", "export", "false", "for",
            "function", "if", "in", "local", "nil",
            "not", "or", "repeat", "return", "then",
            "true", "until", "while", "type", "const",
        ];

        let mut used = std::collections::HashSet::new();

        for symbol in &self.symbols {
            used.insert(symbol.name.clone());
        }

        let mut counter = 0usize;
        let mut suggestions = Vec::new();

        for symbol in &mut self.symbols {
            let replacement = loop {
                let candidate =
                    format!("{}{}", prefix, counter.to_string());

                counter += 1;

                if !used.contains(&candidate)
                    && !KEYWORDS.contains(&candidate.as_str())
                {
                    used.insert(candidate.clone());
                    break candidate;
                }
            };

            symbol.suggested_name = Some(replacement.clone());

            suggestions.push(RenameSuggestion {
                symbol_id: symbol.id,
                original: symbol.name.clone(),
                replacement,
            });
        }

        suggestions
    }

    // ========================================
    // STATISTICS
    // ========================================

    pub fn scope_count(&self) -> usize {
        self.scopes.len()
    }

    pub fn symbol_count(&self) -> usize {
        self.symbols.len()
    }

    pub fn reference_count(&self) -> usize {
        self.references.len()
    }

    pub fn upvalue_count(&self) -> usize {
        self.references
            .iter()
            .filter(|reference| reference.is_upvalue)
            .count()
    }

    pub fn unresolved_count(&self) -> usize {
        self.references
            .iter()
            .filter(|reference| reference.resolved.is_none())
            .count()
    }
}

impl Default for ScopeGraph {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================
// TESTS
// ============================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_local_variable() {
        let mut graph = ScopeGraph::new();

        let id = graph.declare(
            "player",
            SymbolKind::Local,
            SourceSpan::new(0, 12),
            12,
        ).unwrap();

        let reference = graph.record_reference(
            "player",
            SourceSpan::new(20, 26),
            ReferenceKind::Read,
        );

        assert_eq!(graph.references[reference].resolved, Some(id));
    }

    #[test]
    fn handles_shadowing() {
        let mut graph = ScopeGraph::new();

        let outer = graph.declare(
            "value",
            SymbolKind::Local,
            SourceSpan::new(0, 10),
            10,
        ).unwrap();

        graph.enter_scope(ScopeKind::Block, 20);

        let before = graph.record_reference(
            "value",
            SourceSpan::new(21, 26),
            ReferenceKind::Read,
        );

        let inner = graph.declare(
            "value",
            SymbolKind::Local,
            SourceSpan::new(30, 40),
            40,
        ).unwrap();

        let after = graph.record_reference(
            "value",
            SourceSpan::new(45, 50),
            ReferenceKind::Read,
        );

        assert_eq!(graph.references[before].resolved, Some(outer));
        assert_eq!(graph.references[after].resolved, Some(inner));
    }

    #[test]
    fn detects_upvalues() {
        let mut graph = ScopeGraph::new();

        let outer = graph.declare(
            "counter",
            SymbolKind::Local,
            SourceSpan::new(0, 10),
            10,
        ).unwrap();

        graph.enter_scope(ScopeKind::Function, 20);

        let reference = graph.record_reference(
            "counter",
            SourceSpan::new(30, 37),
            ReferenceKind::Read,
        );

        assert_eq!(graph.references[reference].resolved, Some(outer));
        assert!(graph.references[reference].is_upvalue);
    }

    #[test]
    fn respects_declaration_order() {
        let mut graph = ScopeGraph::new();

        graph.declare(
            "future",
            SymbolKind::Local,
            SourceSpan::new(100, 110),
            110,
        ).unwrap();

        let reference = graph.record_reference(
            "future",
            SourceSpan::new(20, 26),
            ReferenceKind::Read,
        );

        assert_eq!(graph.references[reference].resolved, None);
    }

    #[test]
    fn generates_unique_renames() {
        let mut graph = ScopeGraph::new();

        graph.declare(
            "first",
            SymbolKind::Local,
            SourceSpan::new(0, 5),
            5,
        ).unwrap();

        graph.declare(
            "second",
            SymbolKind::Parameter,
            SourceSpan::new(10, 16),
            16,
        ).unwrap();

        let suggestions = graph.suggest_renames("_mv");

        assert_eq!(suggestions.len(), 2);
        assert_ne!(
            suggestions[0].replacement,
            suggestions[1].replacement
        );
    }

    #[test]
    fn cannot_pop_root_scope() {
        let mut graph = ScopeGraph::new();

        assert!(graph.leave_scope(10).is_err());
    }
}
