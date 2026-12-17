
use full_moon::{
    ast::{Ast, LocalAssignment},
    visitors::Visitor,
};

#[derive(Debug, Default, Clone)]
pub struct ScopeVisitor {
    local_names: Vec<String>,
}

impl ScopeVisitor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn analyze(ast: &Ast) -> Self {
        let mut visitor = Self::new();
        visitor.visit_ast(ast);
        visitor
    }

    pub fn local_names(&self) -> &[String] {
        &self.local_names
    }

    pub fn declaration_count(&self) -> usize {
        self.local_names.len()
    }

    pub fn into_names(self) -> Vec<String> {
        self.local_names
    }
}

impl Visitor for ScopeVisitor {
    fn visit_local_assignment(
        &mut self,
        node: &LocalAssignment,
    ) {
        for name in node.names().iter() {
            self.local_names.push(
                name.token().to_string()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_local_variables() {
        let source = r#"
            local first = 1
            local second = 2
            local third, fourth = 3, 4
        "#;

        let ast = full_moon::parse(source).unwrap();
        let visitor = ScopeVisitor::analyze(&ast);

        assert_eq!(
            visitor.local_names(),
            &[
                "first",
                "second",
                "third",
                "fourth"
            ]
        );

        assert_eq!(visitor.declaration_count(), 4);
    }

    #[test]
    fn collects_nested_local_variables() {
        let source = r#"
            local outer = 1

            local function test()
                local inner = 2
            end
        "#;

        let ast = full_moon::parse(source).unwrap();
        let visitor = ScopeVisitor::analyze(&ast);

        assert_eq!(visitor.declaration_count(), 2);
    }

    #[test]
    fn handles_empty_source() {
        let ast = full_moon::parse("").unwrap();
        let visitor = ScopeVisitor::analyze(&ast);

        assert_eq!(visitor.declaration_count(), 0);
    }
}
