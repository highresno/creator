//! Reading his code: the ONE place that knows the parser. What is done with it is in `translate.rs` and `written.rs`.

use app_project::Fault;
use oxc_allocator::Allocator;
use oxc_ast::ast::{CallExpression, ComputedMemberExpression, Expression, Program};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::{ParseOptions, Parser};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType};
use std::borrow::Cow;

/// Longer than anybody writes. Keeps the deepest nesting inside `STACK`.
const MAX_LENGTH: usize = 20_000;
/// More lines that begin with a bracket than anybody writes. Each one is read again, so this keeps it quick.
const MAX_BRACKETS: usize = 200;
const STACK: usize = 256 * 1024 * 1024;

/// Reads the code and hands it on. The text given to `then` can have a few more `;` than `code`, on the same lines.
pub fn parsed<T>(code: &str, then: impl FnOnce(&Program<'_>, &Scoping, &str) -> T) -> Result<T, Fault> {
    if code.len() > MAX_LENGTH {
        return Err(Fault::code("too_long", ""));
    }
    // Asked first, because on Windows `stacker` measures a thread the first time it is asked. Inside `grow` it would
    // measure the new stack, and take that for the thread's own from then on.
    let _ = stacker::remaining_stack();
    // Every bracket is a call deeper for a parser. The room is only set aside, not used.
    stacker::grow(STACK, || {
        let code = with_line_ends(code);
        let memory = Allocator::default();
        let program = parse(&memory, &code)?;
        let found = SemanticBuilder::new().with_check_syntax_error(true).build(&program);
        if let Some(error) = found.diagnostics.first() {
            let at = error.labels.first().map(|l| l.offset());
            return Err(syntax(&code, &error.message, at));
        }
        Ok(then(&program, found.semantic.scoping(), &code))
    })
}

fn parse<'a>(memory: &'a Allocator, code: &'a str) -> Result<Program<'a>, Fault> {
    let options = ParseOptions { allow_return_outside_function: true, ..ParseOptions::default() };
    let done = Parser::new(memory, code, SourceType::script()).with_options(options).parse();
    match done.diagnostics.first() {
        Some(error) => Err(syntax(code, &error.message, error.labels.first().map(|l| l.offset()))),
        None => Ok(done.program),
    }
}

fn syntax(code: &str, message: &str, at: Option<u32>) -> Fault {
    let line = at.and_then(|at| code.get(..at as usize)).map(line_of);
    Fault::Code { what: "syntax", detail: message.into(), line }
}

/// The line after this text.
pub fn line_of(before: &str) -> u32 {
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// JavaScript reads `x = 5` and `[x, 0]` on the next line as one thing: 5[x, 0]. Nobody means that, so a line that
/// begins with a bracket begins something new, where that can be read at all.
fn with_line_ends(code: &str) -> Cow<'_, str> {
    let mut out = Cow::Borrowed(code);
    let mut from = 0;
    for _ in 0..MAX_BRACKETS {
        let memory = Allocator::default();
        let Ok(program) = parse(&memory, &out) else { return out };
        let mut look = Brackets { code: &out, from, found: None };
        look.visit_program(&program);
        let Some(at) = look.found else { return out };
        let (before, after) = out.split_at(at);
        let better = format!("{before};{after}");
        from = at + 1;
        if parse(&Allocator::default(), &better).is_ok() {
            out = Cow::Owned(better);
            from += 1;
        }
    }
    out
}

/// The first place from `from` on where a value goes on with a bracket on a new line.
struct Brackets<'c> {
    code: &'c str,
    from: usize,
    found: Option<usize>,
}

impl Brackets<'_> {
    fn look(&mut self, value: &Expression<'_>, bracket: char) {
        let end = value.span().end as usize;
        let gap = self.code.get(end..).and_then(|rest| rest.find(bracket).and_then(|n| rest.get(..n)));
        let at = end + gap.map_or(0, str::len);
        if at >= self.from && gap.is_some_and(|g| g.contains('\n') && g.trim().is_empty()) {
            self.found = Some(self.found.map_or(at, |f| f.min(at)));
        }
    }
}

impl<'a> Visit<'a> for Brackets<'_> {
    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        if !it.optional {
            self.look(&it.object, '[');
        }
        walk::walk_computed_member_expression(self, it);
    }
    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if !it.optional {
            self.look(&it.callee, '(');
        }
        walk::walk_call_expression(self, it);
    }
}
