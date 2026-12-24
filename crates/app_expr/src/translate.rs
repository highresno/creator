//! From what is saved to what the engine can run. JavaScript can not add two lists or look at a value that is more than
//! a number, so `a + b` becomes a call, the words of the language are looked up, every loop and function counts its
//! steps, and the last thing said is the answer. Lines stay where they are, so an error can say which one.

use crate::parse::parsed;
use crate::tokens::{Piece, pieces};
use app_project::Fault;
use oxc_ast::ast::{
    ArrowFunctionBody, ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, AwaitExpression, BigIntLiteral,
    BinaryExpression, CallExpression, CatchClause, ConditionalExpression, Directive, DoWhileStatement, Expression,
    ExpressionStatement, ForInStatement, ForOfStatement, ForStatement, Function, FunctionBody, IdentifierReference,
    IfStatement, ImportExpression, LogicalExpression, ObjectProperty, SpreadElement, Statement, SwitchStatement,
    TaggedTemplateExpression, TemplateLiteral, UnaryExpression, WhileStatement, WithStatement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Scoping;
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeSet, HashSet};

/// What the engine gives the code, in the order `language.js` gives them.
const GIVEN: &str = "$$,$$v,$$t,$$add,$$sub,$$mul,$$div,$$rem,$$pow,$$put,$$all,$$n,$$c";

/// `words` = what the language has. The result is a function of `GIVEN`.
pub fn translate(source: &str, words: &HashSet<String>) -> Result<String, Fault> {
    let mut code = String::new();
    for piece in pieces(source) {
        match piece {
            Piece::Code(c) => code.push_str(c),
            Piece::Ref(n) => code.push_str(&format!("'\\u0002{n}'")),
            Piece::Word(w) => code.push_str(&format!("'\\u0001{w}'")),
            Piece::SaidRef(n) => code.push_str(&format!("$$n('\\u0002{n}')")),
            Piece::SaidWord(w) => code.push_str(&format!("$$n('\\u0001{w}')")),
        }
    }
    parsed(&code, |program, scoping, code| {
        let mut own = BTreeSet::new();
        for (name, uses) in scoping.root_unresolved_references() {
            if uses.iter().any(|id| scoping.get_reference(*id).is_write()) {
                own.insert(name.to_string());
            }
        }
        let mut rewrite =
            Rewrite { code: code.text, scoping, words, own: &own, depth: 0, edits: Vec::new(), refused: None };
        rewrite.visit_program(program);
        let refused = rewrite.refused.take();
        let body = rewrite.finish();
        match refused {
            Some(fault) => Err(fault),
            None => Ok(format!("({GIVEN})=>{{{}var $$r;{body}\nreturn $$r}}", declared(&own, words))),
        }
    })?
}

/// A name he gives a value without `var` is his own, for this run.
fn declared(own: &BTreeSet<String>, words: &HashSet<String>) -> String {
    let one = |name: &String| match words.contains(name) {
        true => format!("var {name}=$$.{name};"),
        false => format!("var {name};"),
    };
    own.iter().map(one).collect()
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Close,
    Open,
    Replace,
}

struct Edit {
    at: u32,
    kind: Kind,
    /// Closing goes from the inside out.
    order: i64,
    end: u32,
    text: String,
}

struct Rewrite<'c> {
    code: &'c str,
    scoping: &'c Scoping,
    words: &'c HashSet<String>,
    own: &'c BTreeSet<String>,
    /// How many functions we are inside.
    depth: usize,
    edits: Vec<Edit>,
    refused: Option<Fault>,
}

impl Rewrite<'_> {
    fn push(&mut self, at: u32, kind: Kind, end: u32, text: String) {
        let count = i64::try_from(self.edits.len()).unwrap_or(i64::MAX);
        let order = if kind == Kind::Close { -count } else { count };
        self.edits.push(Edit { at, kind, order, end, text });
    }
    fn open(&mut self, at: u32, text: &str) {
        self.push(at, Kind::Open, at, text.to_owned());
    }
    fn close(&mut self, at: u32, text: &str) {
        self.push(at, Kind::Close, at, text.to_owned());
    }
    fn wrap(&mut self, span: Span, before: &str, after: &str) {
        self.open(span.start, before);
        self.close(span.end, after);
    }
    /// Puts `text` in the place of what is between two things, and keeps the lines.
    fn between(&mut self, from: u32, to: u32, text: &str) {
        let gap = self.code.get(from as usize..to as usize).unwrap_or_default();
        let lines = "\n".repeat(gap.matches('\n').count());
        self.push(from, Kind::Replace, to, format!("{text}{lines}"));
    }

    fn finish(mut self) -> String {
        self.edits.sort_by(|a, b| (a.at, &a.kind, a.order).cmp(&(b.at, &b.kind, b.order)));
        let mut out = String::with_capacity(self.code.len() * 2);
        let mut done = 0;
        for edit in &self.edits {
            out.push_str(self.code.get(done as usize..edit.at as usize).unwrap_or_default());
            out.push_str(&edit.text);
            done = edit.end.max(done);
        }
        out.push_str(self.code.get(done as usize..).unwrap_or_default());
        out
    }

    fn refuse(&mut self, span: Span) {
        let text = |a: u32, b: u32| self.code.get(a as usize..b as usize).unwrap_or_default();
        let line = Some(crate::parse::line_of(text(0, span.start)));
        let word = text(span.start, span.end).split_whitespace().next().unwrap_or_default();
        self.refused.get_or_insert(Fault::Code { what: "not_allowed", detail: word.into(), line });
    }

    /// Where a plain value is needed, not something that can be asked: before `==`, in `if`.
    fn plain(&mut self, it: &Expression<'_>) {
        let known = match it.without_parentheses() {
            Expression::Identifier(id) => self.is_unknown(id),
            Expression::BinaryExpression(_) | Expression::UnaryExpression(_) => true,
            other => other.is_literal(),
        };
        if !known {
            self.wrap(it.span(), "$$v(", ")");
        }
    }

    fn is_global(&self, id: &IdentifierReference<'_>) -> bool {
        id.reference_id.get().is_none_or(|r| self.scoping.get_reference(r).symbol_id().is_none())
    }

    fn is_word(&self, id: &IdentifierReference<'_>) -> bool {
        self.is_global(id) && self.words.contains(id.name.as_str()) && !self.own.contains(id.name.as_str())
    }

    /// Not his and not a word: `typeof x` may ask about it all the same.
    fn is_unknown(&self, id: &IdentifierReference<'_>) -> bool {
        self.is_global(id) && !self.words.contains(id.name.as_str()) && !self.own.contains(id.name.as_str())
    }

    fn counted(&mut self, body: &Statement<'_>) {
        match body {
            Statement::BlockStatement(block) => self.open(block.span.start + 1, "$$t();"),
            other => self.wrap(other.span(), "{$$t();", "}"),
        }
    }

    /// What is put in a text.
    fn texts(&mut self, it: &TemplateLiteral<'_>) {
        for one in &it.expressions {
            self.plain(one);
            self.visit_expression(one);
        }
    }

    fn answer(&mut self, span: Span) {
        if self.depth == 0 {
            self.wrap(span, "$$r=(", ")");
        }
    }
}

fn helper(op: BinaryOperator) -> Option<&'static str> {
    Some(match op {
        BinaryOperator::Addition => "$$add",
        BinaryOperator::Subtraction => "$$sub",
        BinaryOperator::Multiplication => "$$mul",
        BinaryOperator::Division => "$$div",
        BinaryOperator::Remainder => "$$rem",
        BinaryOperator::Exponential => "$$pow",
        _ => return None,
    })
}

impl<'a> Visit<'a> for Rewrite<'_> {
    fn visit_directive(&mut self, it: &Directive<'a>) {
        self.answer(it.expression.span);
    }

    fn visit_expression_statement(&mut self, it: &ExpressionStatement<'a>) {
        self.answer(it.expression.span());
        walk::walk_expression_statement(self, it);
    }

    fn visit_binary_expression(&mut self, it: &BinaryExpression<'a>) {
        if let Some(name) = helper(it.operator) {
            self.wrap(it.span, &format!("{name}("), ")");
            self.between(it.left.span().end, it.right.span().start, ",");
        } else if it.operator.is_equality() || it.operator.is_compare() {
            self.plain(&it.left);
            self.plain(&it.right);
        }
        walk::walk_binary_expression(self, it);
    }

    fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
        let number = matches!(it.argument, Expression::NumericLiteral(_));
        match it.operator {
            UnaryOperator::UnaryNegation | UnaryOperator::UnaryPlus if !number => {
                let by = if it.operator == UnaryOperator::UnaryPlus { ",1)" } else { ",-1)" };
                self.between(it.span.start, it.argument.span().start, "$$mul(");
                self.close(it.span.end, by);
            }
            UnaryOperator::LogicalNot | UnaryOperator::Typeof => self.plain(&it.argument),
            _ => {}
        }
        walk::walk_unary_expression(self, it);
    }

    fn visit_logical_expression(&mut self, it: &LogicalExpression<'a>) {
        if !it.operator.is_coalesce() {
            self.plain(&it.left);
        }
        walk::walk_logical_expression(self, it);
    }

    fn visit_conditional_expression(&mut self, it: &ConditionalExpression<'a>) {
        self.plain(&it.test);
        walk::walk_conditional_expression(self, it);
    }

    fn visit_if_statement(&mut self, it: &IfStatement<'a>) {
        self.plain(&it.test);
        walk::walk_if_statement(self, it);
    }

    fn visit_switch_statement(&mut self, it: &SwitchStatement<'a>) {
        self.plain(&it.discriminant);
        walk::walk_switch_statement(self, it);
    }

    /// `a += b` is `a = a + b`; for a place in a list or an object the place is worked out once.
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if let Some(name) = it.operator.to_binary_operator().and_then(helper) {
            let right = it.right.span().start;
            match &it.left {
                AssignmentTarget::AssignmentTargetIdentifier(id) => {
                    self.between(id.span.end, right, &format!("={name}({},", id.name));
                    self.close(it.span.end, ")");
                }
                AssignmentTarget::StaticMemberExpression(to) if !to.object.is_super() => {
                    self.wrap(it.span, "$$put(", ")");
                    self.between(to.object.span().end, right, &format!(",\"{}\",{name},", to.property.name));
                }
                AssignmentTarget::ComputedMemberExpression(to) if !to.object.is_super() => {
                    self.wrap(it.span, "$$put(", ")");
                    self.between(to.object.span().end, to.expression.span().start, ",");
                    self.between(to.expression.span().end, right, &format!(",{name},"));
                }
                _ => {}
            }
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if self.is_word(it) {
            self.open(it.span.start, "$$.");
        }
    }

    /// `posterizeTime(5)` also changes the words he gives a value himself: they were filled in before it.
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &it.callee
            && id.name == "posterizeTime"
            && self.is_word(id)
        {
            let own = self.own.iter().filter(|n| self.words.contains(*n));
            let again: String = own.map(|name| format!(",{name}=$$.{name}")).collect();
            if !again.is_empty() {
                self.wrap(it.span, "(", &format!("{again})"));
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        if !it.expressions.is_empty() {
            self.wrap(it.span, "$$v(", ")");
        }
        self.texts(it);
    }
    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        self.visit_expression(&it.tag);
        self.texts(&it.quasi);
    }

    fn visit_catch_clause(&mut self, it: &CatchClause<'a>) {
        self.open(it.body.span.start + 1, "$$c();");
        walk::walk_catch_clause(self, it);
    }

    fn visit_spread_element(&mut self, it: &SpreadElement<'a>) {
        self.wrap(it.argument.span(), "$$all(", ")");
        walk::walk_spread_element(self, it);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if it.shorthand {
            // { time } is { time: time }
            let key = it.key.span();
            let key = self.code.get(key.start as usize..key.end as usize).unwrap_or_default();
            self.open(it.span.start, &format!("{key}:"));
        }
        walk::walk_object_property(self, it);
    }

    // ---------- loops and functions ----------

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        if let Some(test) = &it.test {
            self.plain(test);
        }
        self.counted(&it.body);
        walk::walk_for_statement(self, it);
    }
    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.counted(&it.body);
        walk::walk_for_in_statement(self, it);
    }
    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        if it.r#await {
            self.refuse(it.span);
        }
        self.counted(&it.body);
        walk::walk_for_of_statement(self, it);
    }
    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.plain(&it.test);
        self.counted(&it.body);
        walk::walk_while_statement(self, it);
    }
    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.plain(&it.test);
        self.counted(&it.body);
        walk::walk_do_while_statement(self, it);
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        if it.r#async {
            self.refuse(it.span);
        }
        self.depth += 1;
        walk::walk_function(self, it, flags);
        self.depth -= 1;
    }
    fn visit_function_body(&mut self, it: &FunctionBody<'a>) {
        self.open(it.span.start + 1, "$$t();");
        walk::walk_function_body(self, it);
    }
    fn visit_arrow_function_expression(&mut self, it: &ArrowFunctionExpression<'a>) {
        if it.r#async {
            self.refuse(it.span);
        }
        if !matches!(it.body, ArrowFunctionBody::FunctionBody(_)) {
            self.wrap(it.body.span(), "($$t(),", ")");
        }
        self.depth += 1;
        walk::walk_arrow_function_expression(self, it);
        self.depth -= 1;
    }

    // ---------- what an expression can not do: wait, load, or count without an end ----------

    fn visit_await_expression(&mut self, it: &AwaitExpression<'a>) {
        self.refuse(it.span);
    }
    fn visit_with_statement(&mut self, it: &WithStatement<'a>) {
        self.refuse(it.span);
    }
    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        self.refuse(it.span);
    }
    fn visit_big_int_literal(&mut self, it: &BigIntLiteral<'a>) {
        self.refuse(it.span);
    }
}
