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

/// The code as it was read.
pub struct Read<'a> {
    pub text: &'a str,
    /// Where a `;` was put in that he did not write.
    added: &'a [usize],
}

impl Read<'_> {
    /// This part of it, as he typed it.
    pub fn typed(&self, part: std::ops::Range<usize>) -> String {
        let one = |(at, c): (usize, char)| (!self.added.contains(&(part.start + at))).then_some(c);
        self.text.get(part.clone()).unwrap_or_default().char_indices().filter_map(one).collect()
    }
}

/// Reads the code and hands it on, on a thread of its own: every bracket is a call deeper for a parser. All that room is
/// only set aside, also on Windows, where `stacker` would take it.
pub fn parsed<T: Send>(
    code: &str,
    then: impl FnOnce(&Program<'_>, &Scoping, &Read<'_>) -> T + Send,
) -> Result<T, Fault> {
    if code.len() > MAX_LENGTH {
        return Err(Fault::code("too_long", ""));
    }
    let read = || {
        let (code, added) = with_line_ends(code);
        let memory = Allocator::default();
        let program = parse(&memory, &code)?;
        let found = SemanticBuilder::new().with_check_syntax_error(true).build(&program);
        if let Some(error) = found.diagnostics.first() {
            let at = error.labels.first().map(|l| l.offset());
            return Err(syntax(&code, &error.message, at));
        }
        Ok(then(&program, found.semantic.scoping(), &Read { text: &code, added: &added }))
    };
    std::thread::scope(|scope| {
        let reader = std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, read);
        let done = reader.map_err(|e| Fault::code("engine", &e.to_string()))?;
        done.join().unwrap_or_else(|_| Err(Fault::code("too_long", "")))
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
    let fault = |what, detail: &str| Fault::Code { what, detail: detail.into(), line };
    // "Expected `)` but found `EOF`"
    if let Some(wanted) = message.strip_prefix("Expected `").and_then(|m| m.split('`').next()) {
        return fault("missing", wanted);
    }
    if !message.starts_with("Unexpected token") {
        return fault("syntax", message);
    }
    let rest = at.and_then(|at| code.get(at as usize..)).unwrap_or_default();
    let word = rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next().unwrap_or_default();
    match rest.chars().next() {
        None => fault("unfinished", ""),
        Some(_) if !word.is_empty() => fault("unexpected", word),
        Some(sign) => fault("unexpected", sign.encode_utf8(&mut [0; 4])),
    }
}

/// The line after this text.
pub fn line_of(before: &str) -> u32 {
    u32::try_from(before.matches('\n').count() + 1).unwrap_or(u32::MAX)
}

/// JavaScript reads `x = 5` and `[x, 0]` on the next line as one thing: 5[x, 0]. Nobody means that, so a line that
/// begins with a bracket begins something new, where that can be read at all.
fn with_line_ends(code: &str) -> (Cow<'_, str>, Vec<usize>) {
    let mut out = Cow::Borrowed(code);
    let (mut from, mut added) = (0, Vec::new());
    for _ in 0..MAX_BRACKETS {
        let memory = Allocator::default();
        let Ok(program) = parse(&memory, &out) else { break };
        let mut look = Brackets { code: &out, from, found: None };
        look.visit_program(&program);
        let Some(at) = look.found else { break };
        let (before, after) = out.split_at(at);
        let better = format!("{before};{after}");
        from = at + 1;
        if parse(&Allocator::default(), &better).is_ok() {
            out = Cow::Owned(better);
            added.push(at);
            from += 1;
        }
    }
    (out, added)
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
