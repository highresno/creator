//! What stands in the lists of the open graph: its inputs and their sections, the outputs of a group, and the lines of a
//! menu or a repeat. Each change is one step.

use super::adding::can_change_inputs;
use crate::{App, Reason};
use app_project::graph::{Entry, Flow, GraphInput};
use app_project::{Edit, EditError, GraphId, ItemId, Name, ParamKey, Value};

/// A line of one of these lists.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Line {
    Input(ParamKey),
    Section(ParamKey),
    /// Of a group.
    Output(ParamKey),
    /// Of the menu or the repeat this node is.
    Of(ItemId, ParamKey),
}

fn named<'a>(e: &'a mut Edit<'_>, graph: GraphId, line: &Line) -> Result<&'a mut Name, EditError> {
    let missing = || EditError::Missing("the line");
    let of = |list: &'a mut Vec<Entry>, key: &ParamKey| list.iter_mut().find(|e| e.key == *key).map(|e| &mut e.name);
    match line {
        Line::Input(key) => Ok(&mut e.input(graph, key.as_str())?.name),
        Line::Section(key) => {
            e.graph(graph)?.sections.iter_mut().find(|s| s.key == *key).map(|s| &mut s.name).ok_or_else(missing)
        }
        Line::Output(key) => of(e.outputs(graph)?, key).ok_or_else(missing),
        Line::Of(node, key) => of(e.lines(graph, *node)?, key).ok_or_else(missing),
    }
}

impl App {
    /// A layer on a locked track keeps its values, so what takes them away waits until it is unlocked.
    pub(super) fn no_user_is_locked(&self) -> Result<(), EditError> {
        can_change_inputs(self).map_err(|_| EditError::Locked)
    }

    fn change_list<T>(
        &mut self,
        step: &'static str,
        change: impl FnOnce(&mut Edit<'_>, GraphId) -> Result<T, EditError>,
    ) -> Result<Option<T>, EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(None) };
        self.store.edit(step, self.place(), |e| change(e, graph)).map(Some)
    }

    /// Nothing typed = the name it had first. `graph` = the one the line is in: a group node shows those of its group.
    pub fn rename_line(&mut self, graph: GraphId, line: &Line, typed: &str) -> Result<(), EditError> {
        self.store.edit("step.rename", self.place(), |e| {
            let name = named(e, graph, line)?;
            *name = name.renamed(typed);
            Ok(())
        })
    }

    /// An input takes the values of those that use it along, so none of them may be on a locked track.
    pub fn can_delete_line(&self, line: &Line) -> Result<(), Reason> {
        if matches!(line, Line::Input(_)) { can_change_inputs(self) } else { Ok(()) }
    }

    pub fn delete_line(&mut self, line: &Line) -> Result<(), EditError> {
        self.can_delete_line(line).map_err(|_| EditError::Locked)?;
        self.change_list("step.delete_line", |e, graph| match line {
            Line::Input(key) => e.remove_input(graph, key.as_str()),
            Line::Section(key) => e.remove_section(graph, key.as_str()),
            Line::Output(key) => e.remove_output(graph, key.as_str()),
            Line::Of(node, key) => e.remove_line(graph, *node, key.as_str()),
        })?;
        Ok(())
    }

    /// One place up or down in a menu, a repeat or the outputs.
    pub fn move_line(&mut self, line: &Line, by: isize) -> Result<(), EditError> {
        let (Line::Output(key) | Line::Of(_, key)) = line else { return Ok(()) };
        self.change_list("step.order", |e, graph| {
            let list = if let Line::Of(node, _) = line { e.lines(graph, *node)? } else { e.outputs(graph)? };
            let at = list.iter().position(|e| e.key == *key).ok_or(EditError::Missing("the line"))?;
            if let Some(to) = at.checked_add_signed(by).filter(|to| *to < list.len()) {
                list.swap(at, to);
            }
            Ok(())
        })?;
        Ok(())
    }

    /// One more line in each of these menu nodes.
    pub fn add_menu_lines(&mut self, nodes: &[ItemId]) -> Result<(), EditError> {
        self.change_list("nodes.menu_item", |e, graph| {
            nodes.iter().try_for_each(|node| e.add_line(graph, *node, Flow::Number, None).map(drop))
        })?;
        Ok(())
    }

    /// The inputs and sections in their new order: an input belongs to the section it comes after.
    pub fn order_inputs(&mut self, order: &[ParamKey]) -> Result<(), EditError> {
        self.change_list("step.order", |e, graph| e.order_inputs(graph, order))?;
        Ok(())
    }

    /// The outputs of a group in their new order.
    pub fn order_outputs(&mut self, order: &[usize]) -> Result<(), EditError> {
        self.change_list("step.order", |e, graph| {
            let list = e.outputs(graph)?;
            let new: Vec<_> = order.iter().filter_map(|n| list.get(*n).cloned()).collect();
            if new.len() == list.len() {
                *list = new;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// Anything about one input: hidden, where its layer comes from, what new users start with, how far it goes.
    pub fn change_input(&mut self, key: &ParamKey, change: impl FnOnce(&mut GraphInput)) -> Result<(), EditError> {
        let Some(was) = self.open_graph().and_then(|g| g.input(key.as_str())).cloned() else { return Ok(()) };
        let mut new = was.clone();
        change(&mut new);
        if new.range != was.range {
            self.no_user_is_locked()?;
        }
        self.change_list("step.change_input", |e, graph| {
            *e.input(graph, key.as_str())? = new;
            Ok(())
        })?;
        Ok(())
    }

    /// The default follows his hand. Ends with `Store::end_drag`.
    pub fn drag_input_default(&mut self, key: &ParamKey, to: &Value) -> Result<(), EditError> {
        let Some(graph) = self.shown_graph().map(|s| s.graph) else { return Ok(()) };
        if !self.store.is_dragging() {
            self.store.begin_drag("step.change_input", self.place())?;
        }
        self.store.drag(|e| {
            e.input(graph, key.as_str())?.default = to.clone();
            Ok(())
        })
    }

    /// `with` = the input that goes into it.
    pub fn add_section(&mut self, with: Option<&ParamKey>) -> Result<(), EditError> {
        self.change_list("nodes.add_section", |e, graph| e.add_section(graph, with.map(ParamKey::as_str)))?;
        Ok(())
    }

    /// Gives it a switch on its line, or takes that away.
    pub fn switch_section(&mut self, key: &ParamKey) -> Result<(), EditError> {
        self.change_list("step.change_section", |e, graph| e.switch_section(graph, key.as_str()))?;
        Ok(())
    }

    /// Closed until he opens it, or open.
    pub fn close_section(&mut self, key: &ParamKey) -> Result<(), EditError> {
        self.change_list("step.change_section", |e, graph| {
            let section = e.graph(graph)?.sections.iter_mut().find(|s| s.key == *key);
            section.ok_or(EditError::Missing("the section"))?.closed ^= true;
            Ok(())
        })?;
        Ok(())
    }

    /// An Inputs node with only this one, here.
    pub fn show_input_at(&mut self, key: &ParamKey, at: [f64; 2]) -> Result<(), EditError> {
        let made = self.change_list("step.add_nodes", |e, graph| super::place::add_view(e, graph, key.clone(), at))?;
        self.pick_nodes(made);
        Ok(())
    }
}
