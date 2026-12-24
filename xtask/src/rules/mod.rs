//! Our own rules. Each one: a function from the files to problems, a message that says how to put it right, and a test
//! with the fault in it. A rule in a document that a machine could check belongs here instead.

mod copies;
mod lists;
mod structure;
mod ui;

use crate::ledger;
use crate::source::File;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub line: usize,
    pub what: String,
    pub fix: &'static str,
}

impl Problem {
    pub fn new(file: &str, line: usize, what: impl Into<String>, fix: &'static str) -> Self {
        Self { file: file.to_owned(), line, what: what.into(), fix }
    }
}

type Rule = fn(&[File]) -> Vec<Problem>;

const RULES: &[Rule] = &[
    structure::layers,
    structure::lints_are_on,
    structure::short_files,
    structure::no_switched_off_tests,
    structure::a_failed_save_is_told,
    structure::agents_is_short,
    structure::named_files_exist,
    structure::old_files_are_unchanged,
    structure::names_are_made_in_one_place,
    ui::only_tokens,
    ui::only_our_own_controls,
    ui::keys_go_through_the_list,
    ui::words_come_from_the_table,
    ui::no_old_project,
    ui::the_rest_has_no_words,
    ui::english_only,
    copies::no_copied_code,
    copies::no_function_twice,
    copies::formulas_have_a_home,
    lists::approved_keys_are_his,
    lists::labels_are_there,
    lists::components_are_there,
    lists::libraries_have_a_licence,
    ledger::is_in_order,
    ledger::has_it_all,
];

pub fn all(files: &[File]) -> Vec<Problem> {
    RULES.iter().flat_map(|rule| rule(files)).collect()
}
