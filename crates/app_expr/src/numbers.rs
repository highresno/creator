//! The numbers in his code, so that he can drag them where they stand. Those with a name of their own (`var speed = 2`)
//! are values under the code too.

use crate::parse::parsed;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, ComputedMemberExpression, Expression, ObjectProperty,
    Program, Statement, UnaryExpression, UnaryOperator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::{GetSpan, Span};
use std::ops::Range;

/// A number that is written out in code.
#[derive(Debug, Clone, PartialEq)]
pub struct CodeNumber {
    /// Its letters in the code, with a minus that belongs to it.
    pub letters: Range<usize>,
    pub value: f64,
    /// How many figures he has written after the point.
    pub decimals: u8,
    /// Which one of a list: only whole numbers from 0 mean something.
    pub is_place: bool,
    /// What he calls it.
    pub name: Option<String>,
}

/// In the order they are written. None when the code can not be read.
pub fn numbers(code: &str) -> Vec<CodeNumber> {
    parsed(code, |program, _, read| {
        let mut look = Look { found: Vec::new(), minus: None, place: None, changed: Vec::new() };
        look.visit_program(program);
        let names = names(program, &look.changed);
        let letters = |at: u32| read.typed(0..at as usize).chars().count();
        let one = |found: &Found| {
            let written = read.typed(found.number.start as usize..found.number.end as usize);
            // Not `0xff`, `1e3` or `5.`, which are written so for a reason.
            let is_plain = written.chars().all(|c| c.is_ascii_digit() || c == '.') && !written.ends_with('.');
            let value = written.parse::<f64>().ok().filter(|_| is_plain)?;
            Some(CodeNumber {
                letters: letters(found.span.start)..letters(found.span.end),
                value: if found.span == found.number { value } else { -value },
                decimals: written.split_once('.').map_or(0, |(_, rest)| rest.len().min(6) as u8),
                is_place: found.is_place,
                name: names.iter().find(|(_, span)| *span == found.span).map(|(name, _)| name.clone()),
            })
        };
        look.found.iter().filter_map(one).collect()
    })
    .unwrap_or_default()
}

/// The code with another number at that place.
pub fn with_number(code: &str, number: &CodeNumber, written: &str) -> String {
    let before: String = code.chars().take(number.letters.start).collect();
    let after: String = code.chars().skip(number.letters.end).collect();
    // `5 - 3` with -3 is `5 - (-3)`, never `5 - -3` run together.
    let was_negative = code.chars().nth(number.letters.start) == Some('-');
    let own = before.trim_end().ends_with(['(', ',', '=', '[', ';', ':', '?']) || before.trim().is_empty();
    if written.starts_with('-') && !was_negative && !own {
        return format!("{before}({written}){after}");
    }
    format!("{before}{written}{after}")
}

struct Found {
    /// With its minus.
    span: Span,
    number: Span,
    is_place: bool,
}

struct Look {
    found: Vec<Found>,
    /// The minus just before the number that is read next, with it.
    minus: Option<Span>,
    /// What is in the brackets after a list.
    place: Option<Span>,
    /// Names that get a value somewhere, once for each time.
    changed: Vec<String>,
}

impl<'a> Visit<'a> for Look {
    fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
        if it.operator == UnaryOperator::UnaryNegation && matches!(it.argument, Expression::NumericLiteral(_)) {
            self.minus = Some(it.span);
        }
        walk::walk_unary_expression(self, it);
        self.minus = None;
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        self.visit_expression(&it.object);
        self.place = Some(it.expression.span());
        self.visit_expression(&it.expression);
        self.place = None;
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        self.visit_expression(&it.value);
    }

    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(name) = &it.left {
            self.changed.push(name.name.to_string());
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_numeric_literal(&mut self, it: &oxc_ast::ast::NumericLiteral<'a>) {
        let span = self.minus.unwrap_or(it.span);
        self.found.push(Found { span, number: it.span, is_place: self.place == Some(span) });
    }
}

/// `var speed = 2` and `speed = 2`, not inside anything. One that is only a start for counting has no name here.
fn names(program: &Program<'_>, changed: &[String]) -> Vec<(String, Span)> {
    let times = |name: &str| changed.iter().filter(|c| *c == name).count();
    let mut out: Vec<(String, Span)> = Vec::new();
    for line in &program.body {
        match line {
            Statement::VariableDeclaration(all) => {
                for one in &all.declarations {
                    if let (BindingPattern::BindingIdentifier(name), Some(value)) = (&one.id, &one.init)
                        && times(&name.name) == 0
                    {
                        out.push((name.name.to_string(), value.span()));
                    }
                }
            }
            Statement::ExpressionStatement(line) => {
                if let Expression::AssignmentExpression(set) = &line.expression
                    && let AssignmentTarget::AssignmentTargetIdentifier(name) = &set.left
                    && set.operator.is_assign()
                    && times(&name.name) == 1
                {
                    out.push((name.name.to_string(), set.right.span()));
                }
            }
            _ => {}
        }
    }
    out
}
