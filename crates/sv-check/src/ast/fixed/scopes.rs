//! A Python file's functions, and what was already found out about the names in them (backlog 1088).
//!
//! Every use of a name was once judged from nothing: the function around it looked for by climbing, which the parser's
//! library does from the top of the file for each step, and all that the function binds gathered again. A line that
//! joined 450 names took `sv` 18 seconds, and seven lines of names built from one another took it longer than anyone
//! would wait. Here the functions are found once, and each answer is kept.

use super::*;
use std::cell::{OnceCell, RefCell};

/// What an answer about a name rests on, which is all it may be kept by: the function (its place in `Scopes`), the
/// name, how many names deep the judging was, and how many lists.
pub(super) type Asked = (usize, String, u8, u8);

#[derive(Debug, Default)]
pub(in crate::ast) struct Scopes<'t> {
    /// In the order they start, so an outer one comes before those inside it.
    all: Vec<Scope<'t>>,
    /// Where the first guard on a name ends.
    pub(super) guards: Kept<Option<usize>>,
    /// Whether the one value a name is given is fixed text.
    pub(super) values: Kept<bool>,
    /// Where a list is used in a way that may change it.
    pub(super) lists: Kept<Option<Vec<usize>>>,
}

#[derive(Debug)]
struct Scope<'t> {
    node: tree_sitter::Node<'t>,
    /// The scope right around this one.
    outer: Option<usize>,
    bindings: OnceCell<BTreeMap<String, Vec<Binding<'t>>>>,
    unseen: RefCell<BTreeMap<String, bool>>,
}

/// Answers already worked out.
#[derive(Debug, Default)]
pub(super) struct Kept<T>(RefCell<BTreeMap<Asked, T>>);

impl<T: Clone> Kept<T> {
    /// The answer kept, or the one `work` gives, which may itself ask for others.
    pub(super) fn once(&self, asked: Asked, work: impl FnOnce() -> T) -> T {
        if let Some(known) = self.0.borrow().get(&asked) {
            return known.clone();
        }
        let answer = work();
        self.0.borrow_mut().insert(asked, answer.clone());
        answer
    }
}

impl<'t> Scopes<'t> {
    pub(in crate::ast) fn of(root: tree_sitter::Node<'t>) -> Scopes<'t> {
        fn gather<'t>(node: tree_sitter::Node<'t>, outer: Option<usize>, all: &mut Vec<Scope<'t>>) {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                let mut around = outer;
                if matches!(
                    child.kind(),
                    "function_definition" | "lambda" | "class_definition"
                ) {
                    around = Some(all.len());
                    all.push(Scope {
                        node: child,
                        outer,
                        bindings: OnceCell::new(),
                        unseen: RefCell::default(),
                    });
                }
                gather(child, around, all);
            }
        }
        let mut scopes = Scopes::default();
        gather(root, None, &mut scopes.all);
        scopes
    }

    /// The function a name sits in, directly: a lambda or a class in between is a scope of its own, and gives none.
    pub(in crate::ast) fn function_around(&self, name: tree_sitter::Node) -> Option<usize> {
        let started = self
            .all
            .partition_point(|s| s.node.start_byte() <= name.start_byte());
        let mut at = started.checked_sub(1)?;
        while self.all[at].node.end_byte() < name.end_byte() {
            at = self.all[at].outer?;
        }
        (self.all[at].node.kind() == "function_definition").then_some(at)
    }

    pub(in crate::ast) fn node(&self, at: usize) -> tree_sitter::Node<'t> {
        self.all[at].node
    }

    /// Everything the function binds.
    pub(super) fn bindings(&self, at: usize, source: &[u8]) -> &BTreeMap<String, Vec<Binding<'t>>> {
        let scope = &self.all[at];
        scope.bindings.get_or_init(|| {
            let mut found = BTreeMap::new();
            collect_bindings(scope.node, source, &mut found);
            found
        })
    }

    /// `binds_unseen`, asked once of each name.
    pub(super) fn binds_unseen(&self, at: usize, name: &str, source: &[u8]) -> bool {
        let scope = &self.all[at];
        if let Some(known) = scope.unseen.borrow().get(name) {
            return *known;
        }
        let unseen = binds_unseen(scope.node, name, source);
        scope.unseen.borrow_mut().insert(name.to_owned(), unseen);
        unseen
    }

    /// Lets go of every answer that rests on which of the file's names, tables, and functions are fixed, when one more
    /// is found to be.
    pub(super) fn forget(&mut self) {
        self.guards.0.get_mut().clear();
        self.values.0.get_mut().clear();
        self.lists.0.get_mut().clear();
    }
}
