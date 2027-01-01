//! An address handed to a function that writes the routes: `const register = (base) => { app.use(base, notes) }`, and then
//! `register('/api')`, `['/api', '/v1'].forEach(register)`, or the same list with the function written in its place.
//!
//! What is in such a function is written once for each address it is given, **where it is called** and not where it
//! stands, since that is when Express comes to it. Only a call in the same file is followed.
//!
//! A parameter hides every other thing of its name. One given something the code does not say, or changed in the function,
//! is not known, and is never read as what some other file gives that name.

use super::{Reader, arguments_of, bare, text, walk};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// What the parameters in reach were given, `None` for what the code does not say.
pub(super) type Given = BTreeMap<String, Option<String>>;

/// One time a piece of code runs.
#[derive(Clone, Default)]
pub(super) struct Time {
    /// Where the calls that lead to it are written, the outermost first.
    pub at: Vec<usize>,
    pub given: Given,
}

/// The most times one function is followed. One called more often is a helper, and no list of addresses.
const MOST_TIMES: usize = 50;

/// How many functions deep a call is followed.
const DEEPEST: usize = 4;

/// The functions, lists, and calls of one file.
pub(super) struct Handed<'t, 's> {
    source: &'s str,
    /// What each name is made as, once for each time it is given something.
    made_as: BTreeMap<&'s str, Vec<Node<'t>>>,
    /// The calls of a function by its name, and the calls that hand its name on, as `bases.forEach(register)` does.
    calls: BTreeMap<&'s str, Vec<Node<'t>>>,
}

struct Parameter<'t> {
    /// Its name, when it is one plain name.
    name: Option<String>,
    unless_given: Option<Node<'t>>,
    /// Every name it makes.
    names: Vec<String>,
}

impl<'t, 's> Handed<'t, 's> {
    pub fn of(root: Node<'t>, source: &'s str) -> Self {
        let mut out = Handed {
            source,
            made_as: BTreeMap::new(),
            calls: BTreeMap::new(),
        };
        walk(root, &mut |node| {
            let field = |name| node.child_by_field_name(name);
            match node.kind() {
                "function_declaration" => {
                    if let Some(name) = field("name") {
                        out.made_as
                            .entry(text(name, source))
                            .or_default()
                            .push(node);
                    }
                }
                "variable_declarator" => {
                    if let Some(name) = field("name") {
                        let value = field("value").map_or(node, bare);
                        out.made_as
                            .entry(text(name, source))
                            .or_default()
                            .push(value);
                    }
                }
                "assignment_expression" | "augmented_assignment_expression" => {
                    if let Some(left) = field("left") {
                        out.made_as
                            .entry(text(left, source))
                            .or_default()
                            .push(node);
                    }
                }
                "call_expression" => {
                    let called = match field("function") {
                        Some(function) if function.kind() == "identifier" => Some(function),
                        _ => list_of(node, source).and_then(|(_, by)| by),
                    };
                    if let Some(called) = called.filter(|c| c.kind() == "identifier") {
                        out.calls
                            .entry(text(called, source))
                            .or_default()
                            .push(node);
                    }
                }
                _ => {}
            }
        });
        out
    }

    /// The one thing a name is made as. None when it is made twice, or given something else later.
    fn once(&self, name: &str) -> Option<Node<'t>> {
        match self.made_as.get(name)?.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Each time `node` runs, as far as the code says: once, where it stands, when nothing is known to be handed to it.
    pub fn times(&self, reader: &Reader, node: Node<'t>) -> Vec<Time> {
        self.within(reader, node, &mut Vec::new())
    }

    fn within(&self, reader: &Reader, node: Node<'t>, inside: &mut Vec<usize>) -> Vec<Time> {
        let mut now = node;
        let function = loop {
            match now.parent() {
                Some(around) if is_function(around) => break around,
                Some(around) => now = around,
                None => return vec![Time::default()],
            }
        };
        let parameters = self.parameters(function);
        // A function that calls itself would go around for ever.
        if inside.len() < DEEPEST && !inside.contains(&function.id()) {
            inside.push(function.id());
            let times = self.handed_to(reader, function, &parameters, inside);
            inside.pop();
            let any_said = times.iter().any(|time| {
                let said = |name: &String| time.given.get(name).is_some_and(Option::is_some);
                parameters.iter().flat_map(|p| &p.names).any(said)
            });
            if any_said && times.len() <= MOST_TIMES {
                return times;
            }
        }
        let mut times = self.within(reader, function, inside);
        for time in &mut times {
            for name in parameters.iter().flat_map(|p| &p.names) {
                time.given.insert(name.clone(), None);
            }
        }
        times
    }

    fn handed_to(
        &self,
        reader: &Reader,
        function: Node<'t>,
        parameters: &[Parameter<'t>],
        inside: &mut Vec<usize>,
    ) -> Vec<Time> {
        let mut out = Vec::new();
        for call in self.calls_of(function) {
            if out.len() > MOST_TIMES {
                break;
            }
            for outer in self.within(reader, call, inside) {
                let each: Vec<Vec<Node>> = match list_of(call, self.source) {
                    // What a list hands on besides the thing itself is its number, and the list.
                    Some((list, _)) => match self.listed(list) {
                        Some(things) => things.into_iter().map(|one| vec![one]).collect(),
                        None => vec![Vec::new()],
                    },
                    None => vec![
                        call.child_by_field_name("arguments")
                            .map(arguments_of)
                            .unwrap_or_default(),
                    ],
                };
                for (n, arguments) in each.iter().enumerate() {
                    let mut time = outer.clone();
                    time.at.extend([call.start_byte(), n]);
                    let spread = arguments.iter().any(|a| a.kind() == "spread_element");
                    for (place, parameter) in parameters.iter().enumerate() {
                        for name in &parameter.names {
                            time.given.insert(name.clone(), None);
                        }
                        let Some(name) = &parameter.name else {
                            continue;
                        };
                        let said = match arguments.get(place) {
                            _ if spread || self.changed_in(function, name) => None,
                            Some(argument) => reader.says(*argument, self.source, &outer.given),
                            // A list whose things are not known hands on something all the same.
                            None if list_of(call, self.source).is_some() => None,
                            None => parameter
                                .unless_given
                                .and_then(|value| reader.says(value, self.source, &outer.given)),
                        };
                        time.given.insert(name.clone(), said);
                    }
                    out.push(time);
                }
            }
        }
        out
    }

    /// The calls that run a function: by its name, or the one it is written in the middle of.
    fn calls_of(&self, function: Node<'t>) -> Vec<Node<'t>> {
        if let Some(call) = function.parent().and_then(|a| a.parent())
            && list_of(call, self.source).is_some_and(|(_, by)| by == Some(function))
        {
            return vec![call];
        }
        let name = match function.kind() {
            "function_declaration" => function.child_by_field_name("name"),
            _ => function
                .parent()
                .filter(|p| p.kind() == "variable_declarator")
                .and_then(|p| p.child_by_field_name("name")),
        };
        let Some(name) = name.map(|n| text(n, self.source)) else {
            return Vec::new();
        };
        if self.once(name) != Some(function) {
            return Vec::new();
        }
        self.calls.get(name).cloned().unwrap_or_default()
    }

    /// The things in `['/api', '/v1']` and `new Set(['/api'])`, written there or under a name.
    fn listed(&self, list: Node<'t>) -> Option<Vec<Node<'t>>> {
        let mut now = bare(list);
        if now.kind() == "identifier" {
            now = self.once(text(now, self.source))?;
        }
        if now.kind() == "new_expression"
            && text(now.child_by_field_name("constructor")?, self.source) == "Set"
        {
            now = bare(now.child_by_field_name("arguments")?.named_child(0)?);
        }
        (now.kind() == "array").then(|| arguments_of(now))
    }

    fn changed_in(&self, function: Node<'t>, name: &str) -> bool {
        self.made_as.get(name).into_iter().flatten().any(|made| {
            function.start_byte() <= made.start_byte() && made.end_byte() <= function.end_byte()
        })
    }

    fn parameters(&self, function: Node<'t>) -> Vec<Parameter<'t>> {
        if let Some(one) = function.child_by_field_name("parameter") {
            let name = text(one, self.source).to_owned();
            return vec![Parameter {
                name: Some(name.clone()),
                unless_given: None,
                names: vec![name],
            }];
        }
        let list = function.child_by_field_name("parameters");
        let mut out = Vec::new();
        for one in list.map(arguments_of).unwrap_or_default() {
            let (pattern, unless_given) = match one.kind() {
                "assignment_pattern" => (
                    one.child_by_field_name("left"),
                    one.child_by_field_name("right"),
                ),
                "required_parameter" | "optional_parameter" => (
                    one.child_by_field_name("pattern"),
                    one.child_by_field_name("value"),
                ),
                _ => (Some(one), None),
            };
            let Some(pattern) = pattern else {
                continue;
            };
            // TypeScript's `this` is no parameter.
            if text(pattern, self.source) == "this" {
                continue;
            }
            let mut names = Vec::new();
            walk(pattern, &mut |n| {
                if matches!(
                    n.kind(),
                    "identifier" | "shorthand_property_identifier_pattern"
                ) {
                    names.push(text(n, self.source).to_owned());
                }
            });
            out.push(Parameter {
                name: (pattern.kind() == "identifier")
                    .then(|| text(pattern, self.source).to_owned()),
                unless_given,
                names,
            });
        }
        out
    }
}

fn is_function(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    )
}

/// For `bases.forEach(register)`: the list, and what is run for each thing in it.
fn list_of<'t>(call: Node<'t>, source: &str) -> Option<(Node<'t>, Option<Node<'t>>)> {
    let function = call.child_by_field_name("function")?;
    let property = function.child_by_field_name("property")?;
    matches!(text(property, source), "forEach" | "map").then_some(())?;
    Some((
        function.child_by_field_name("object")?,
        call.child_by_field_name("arguments")?.named_child(0),
    ))
}
