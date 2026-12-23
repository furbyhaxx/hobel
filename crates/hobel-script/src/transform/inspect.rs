//! Static, opt-in JSX inspection for authoring tools. It never evaluates the module.

use oxc_ast::ast::{ArrayExpression, CallExpression, JSXAttributeItem, JSXElement};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;

use super::{Allocator, Parser, SourceType};

/// A JSX opening tag, with one-based source locations for explicitly named attributes.
pub struct JsxOpening<'a> {
    /// Tag as authored, including component names.
    pub tag: &'a str,
    /// Line of the opening angle bracket.
    pub line: usize,
    /// UTF-16 column of the opening angle bracket.
    pub column: usize,
    /// Attribute names and their lines, excluding spread expressions.
    pub props: Vec<(&'a str, usize)>,
    /// A spread may supply a key that is not statically visible.
    pub spread: bool,
    /// An array element or result of a list mapping expression.
    pub list_item: bool,
}

/// Visit opening tags in source order. Syntax errors are reported by the normal compiler.
pub fn inspect_jsx<'a>(source: &'a str, visit: impl FnMut(JsxOpening<'a>)) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    if !parsed.diagnostics.is_empty() {
        return;
    }
    let mut visitor = Inspector {
        source,
        visit,
        list: false,
        cursor: 0,
        line: 1,
        column: 1,
    };
    visitor.visit_program(&parsed.program);
}

struct Inspector<'a, F> {
    source: &'a str,
    visit: F,
    list: bool,
    cursor: usize,
    line: usize,
    column: usize,
}

impl<'s, F> Inspector<'s, F> {
    fn position(&mut self, offset: usize) -> (usize, usize) {
        if offset < self.cursor {
            return super::byte_to_line_col(self.source, offset);
        }
        for ch in self.source[self.cursor..offset].chars() {
            if ch == '\n' {
                self.line += 1;
                self.column = 1;
            } else {
                self.column += ch.len_utf16();
            }
        }
        self.cursor = offset;
        (self.line, self.column)
    }
}

impl<'a, 's, F: FnMut(JsxOpening<'s>)> Visit<'a> for Inspector<'s, F> {
    fn visit_jsx_element(&mut self, node: &JSXElement<'a>) {
        let (line, column) = self.position(node.span.start as usize);
        let opening = &node.opening_element;
        let mut props = Vec::with_capacity(opening.attributes.len());
        let mut spread = false;
        for attr in &opening.attributes {
            match attr {
                JSXAttributeItem::SpreadAttribute(_) => spread = true,
                JSXAttributeItem::Attribute(attr) => {
                    let span = attr.name.span();
                    props.push((
                        span.source_text(self.source),
                        self.position(span.start as usize).0,
                    ));
                }
            }
        }
        let list_item = std::mem::take(&mut self.list);
        (self.visit)(JsxOpening {
            tag: opening.name.span().source_text(self.source),
            line,
            column,
            props,
            spread,
            list_item,
        });
        walk::walk_jsx_element(self, node);
        self.list = list_item;
    }

    fn visit_array_expression(&mut self, node: &ArrayExpression<'a>) {
        let old = std::mem::replace(&mut self.list, true);
        walk::walk_array_expression(self, node);
        self.list = old;
    }

    fn visit_call_expression(&mut self, node: &CallExpression<'a>) {
        let old = self.list;
        self.list |= node
            .callee
            .as_member_expression()
            .and_then(|m| m.static_property_name())
            .is_some_and(|name| name == "map" || name == "flatMap");
        walk::walk_call_expression(self, node);
        self.list = old;
    }
}
