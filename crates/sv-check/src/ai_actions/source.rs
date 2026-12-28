//! One source file, read into its functions, the tools it gives a model, and what each function does in order.

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;
use tree_sitter::{Node, Parser};

/// The settings that make a library ask a person before a tool runs, their words run together.
const ASKING_SETTINGS: &[&str] = &[
    "needsapproval",
    "requiresapproval",
    "requireapproval",
    "requiresconfirmation",
    "requireconfirmation",
];

/// The settings that pause an agent before its tools run, whichever tool it is.
const PAUSING_SETTINGS: &[&str] = &[
    "interruptbefore",
    "interruptafter",
    "interrupton",
    "canusetool",
    "humaninput",
    "humaninputmode",
];

/// What an app calls to have a person asked around its tools: a part it adds to an agent, or LlamaIndex's events.
const PAUSING_CALLS: &[&str] = &[
    "humanintheloopmiddleware",
    "humanapprovalcallbackhandler",
    "humaninputevent",
    "humanresponseevent",
    "inputrequiredevent",
];

/// Decorators and calls that make a function into a tool, their words run together.
const TOOL_MAKERS: &[&str] = &[
    "tool",
    "functiontool",
    "longrunningfunctiontool",
    "structuredtool",
    "dynamictool",
    "dynamicstructuredtool",
    "betatool",
    "betazodtool",
    "createtool",
    "definetool",
    "fromfunction",
    "fromdefaults",
    "kernelfunction",
    "registerforllm",
    "registerforexecution",
    "toolplain",
];

/// The names a tool's function goes by among a tool's settings, or as a method of a tool's class.
const RUNS: &[&str] = &[
    "execute",
    "func",
    "fn",
    "function",
    "coroutine",
    "callable",
    "handler",
    "run",
    "invoke",
    "_run",
    "_arun",
    "_call",
    "forward",
];

/// A kind of action that is serious because it cannot be taken back, or reaches somebody else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Message,
    Money,
    Delete,
    Command,
}

impl Kind {
    pub(super) fn does(self) -> &'static str {
        match self {
            Kind::Message => "sends a message",
            Kind::Money => "moves money",
            Kind::Delete => "deletes something",
            Kind::Command => "runs a command decided while it runs",
        }
    }
}

/// Which of a function's arguments something is made from, one bit for each by its place. A function with more than 64
/// shares the last bit among the rest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Theirs {
    /// Anything in it comes from them.
    pub(super) any: u64,
    /// It is a command, and the program it runs comes from them.
    pub(super) program: u64,
}

impl Theirs {
    pub(super) const ALL: Theirs = Theirs::at(u64::MAX);

    const fn at(bits: u64) -> Theirs {
        Theirs {
            any: bits,
            program: bits,
        }
    }

    fn place(place: usize) -> Theirs {
        Theirs::at(1 << place.min(63))
    }

    /// The same for a function called with what these are: each argument passed on that is made from one of them.
    pub(super) fn passed_on(self, passes: &[Passed], parameters: &[String]) -> Theirs {
        let mut on = Theirs::default();
        for passed in passes {
            let to = match &passed.to {
                To::Place(place) => Theirs::place(*place).any,
                To::Name(name) => parameters
                    .iter()
                    .position(|p| p == name)
                    .map_or(u64::MAX, |place| Theirs::place(place).any),
                To::From(place) => u64::MAX << (*place).min(63),
            };
            if passed.theirs.any & self.any != 0 {
                on.any |= to;
            }
            if passed.theirs.program & self.program != 0 {
                on.program |= to;
            }
        }
        on
    }
}

/// One argument handed to a call, and what it is made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Passed {
    to: To,
    theirs: Theirs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum To {
    Place(usize),
    Name(String),
    /// Spread over this place and those after it: `*args`.
    From(usize),
}

/// One serious action, with the call that does it and its line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Act {
    pub(super) kind: Kind,
    pub(super) call: String,
    pub(super) line: usize,
    /// The function's arguments that say what it is done to, or, for a command, which program runs.
    pub(super) theirs: u64,
    /// It counts only when the model's choice reaches one of them: a tool that clears up its own old files, or starts a program it chose, is no news.
    pub(super) only_from_arguments: bool,
}

/// What a function does, in the order it does it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Event {
    Acts(Act),
    Asks {
        object: String,
        name: String,
        line: usize,
    },
    Calls {
        object: String,
        name: String,
        passes: Vec<Passed>,
    },
}

/// A function, or a file's own top level, which has no name.
#[derive(Debug)]
pub(super) struct Function {
    pub(super) name: String,
    /// Its arguments' names, in order, without `self`.
    pub(super) parameters: Vec<String>,
    pub(super) events: Vec<Event>,
    /// An argument whose name sounds like somebody's yes.
    pub(super) sounds_like_a_yes: Option<String>,
    /// Whether it reads the tool calls a model asks for.
    pub(super) runs_tool_calls: bool,
}

/// What code that reads a model's tool calls says, in the words of the services' own answers.
const TOOL_CALLS: &[&str] = &[
    "tool_calls",
    "toolCalls",
    "function_call",
    "functionCall",
    "\"tool_use\"",
    "'tool_use'",
];

fn runs_tool_calls(text: &str) -> bool {
    TOOL_CALLS.iter().any(|sign| text.contains(sign))
}

/// How a tool names what it runs.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Given {
    /// A function of this file, by its place.
    Function(usize),
    /// A function by its name.
    Named(String),
    /// Only described, by the name the model is told.
    Described(String),
}

#[derive(Debug)]
pub(super) struct Tool {
    pub(super) name: Option<String>,
    pub(super) line: usize,
    pub(super) given: Given,
    /// A setting on it makes a person's yes needed.
    pub(super) approved: bool,
}

#[derive(Debug, Default)]
pub(super) struct File {
    pub(super) name: String,
    pub(super) python: bool,
    pub(super) functions: Vec<Function>,
    pub(super) tools: Vec<Tool>,
    pub(super) imports: BTreeSet<String>,
    /// Names a table in the file gives to functions: `{"delete_user": remove_account}`.
    pub(super) table: BTreeMap<String, String>,
    /// The lines of settings that pause the whole agent for a person.
    pub(super) pauses: Vec<usize>,
}

/// Reads one file, or nothing when it cannot be parsed.
pub(super) fn read(key: &str, name: &str, text: &str) -> Option<File> {
    let grammar = crate::ast::grammar(key)?;
    let mut parser = Parser::new();
    parser.set_language(&grammar).ok()?;
    let tree = crate::bounded::parse(&mut parser, text)?;
    let lower = text.to_lowercase();
    let mut reader = Reader {
        text,
        python: key == "python",
        libraries: LIBRARIES
            .iter()
            .copied()
            .filter(|library| lower.contains(library))
            .collect(),
        places: HashMap::new(),
        agents: BTreeSet::new(),
        file: File {
            name: name.to_owned(),
            python: key == "python",
            ..File::default()
        },
    };
    let root = tree.root_node();
    reader.functions(root, 0);
    let mut events = Vec::new();
    reader.events(root, true, &mut Scope::default(), &mut events);
    reader.file.functions.push(Function {
        name: String::new(),
        parameters: Vec::new(),
        events,
        sounds_like_a_yes: None,
        runs_tool_calls: runs_tool_calls(text),
    });
    reader.tools(root);
    Some(reader.file)
}

/// How many functions one can be inside and still be read on its own: a module's wrapper, a maker of tools, a class's
/// method, and a few more.
const INNERMOST: usize = 8;

/// What a file has to name before a call with an everyday name, `send` or `exec`, is taken for one of theirs.
const LIBRARIES: &[&str] = &[
    "django",
    "smtplib",
    "sendgrid",
    "resend",
    "postmark",
    "mailgun",
    "yagmail",
    "nodemailer",
    "twilio",
    "child_process",
    "sequelize",
];

struct Reader<'a> {
    text: &'a str,
    /// Which of `LIBRARIES` the file names.
    libraries: BTreeSet<&'static str>,
    python: bool,
    /// A function's node to its place in `file.functions`.
    places: HashMap<usize, usize>,
    /// The variables that hold an agent, whose `.tool` makes a tool.
    agents: BTreeSet<String>,
    file: File,
}

/// What a variable was given that matters when a call is handed it.
#[derive(Clone, Copy)]
struct Held {
    /// SQL that deletes.
    deletes: bool,
    theirs: Theirs,
}

impl Held {
    fn argument(theirs: Theirs) -> Held {
        Held {
            deletes: false,
            theirs,
        }
    }
}

/// What each name holds as code is gone through, put back as each inner function ends.
#[derive(Default)]
struct Scope<'a> {
    now: HashMap<&'a str, Held>,
    before: Vec<(&'a str, Option<Held>)>,
    /// What each piece of code gone through was made from, by its node, so that code inside code is read once.
    made: HashMap<usize, u64>,
}

impl<'a> Scope<'a> {
    fn set(&mut self, name: &'a str, held: Held) {
        self.before.push((name, self.now.insert(name, held)));
    }

    fn get(&self, name: &str) -> Option<&Held> {
        self.now.get(name)
    }

    /// Puts back what every name held when `mark` of them had been set.
    fn back_to(&mut self, mark: usize) {
        for (name, held) in self.before.drain(mark..).rev() {
            match held {
                Some(held) => self.now.insert(name, held),
                None => self.now.remove(name),
            };
        }
    }
}

/// What a function is given besides its arguments from the model.
const NOT_THE_MODELS: &[&str] = &["self", "cls", "ctx", "context", "config", "run_context"];

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

fn line(node: Node) -> usize {
    node.start_position().row + 1
}

fn is_function(node: Node) -> bool {
    matches!(
        node.kind(),
        "function_definition"
            | "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "arrow_function"
            | "method_definition"
            | "lambda"
    )
}

/// A function's arguments, without the object a method is on.
fn parameters_of(function: Node) -> Vec<Node> {
    if let Some(one) = function.child_by_field_name("parameter") {
        return vec![one];
    }
    let mut all = function
        .child_by_field_name("parameters")
        .map(children)
        .unwrap_or_default();
    all.retain(|p| p.kind() != "comment");
    let in_a_class = function
        .parent()
        .map(|p| {
            if p.kind() == "decorated_definition" {
                p.parent()
            } else {
                Some(p)
            }
        })
        .and_then(|p| p?.parent())
        .is_some_and(|p| p.kind() == "class_definition");
    if in_a_class && !all.is_empty() {
        all.remove(0);
    }
    all
}

/// The part of an argument that names it: `id` in `id: str = NONE`, and `{ id }` in `{ id }: Args`.
fn inner_parameter(node: Node) -> Option<Node> {
    match node.kind() {
        "default_parameter" | "typed_default_parameter" => node.child_by_field_name("name"),
        "typed_parameter" => node.named_child(0),
        "required_parameter" | "optional_parameter" => node.child_by_field_name("pattern"),
        "assignment_pattern" | "object_assignment_pattern" => node.child_by_field_name("left"),
        _ => None,
    }
}

/// A name's words, lower case: `requestApproval` and `request_approval` are both "request" and "approval".
fn words(name: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut before = ' ';
    for c in name.chars() {
        if !c.is_alphanumeric() || (c.is_uppercase() && !before.is_uppercase()) {
            out.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(last) = out.last_mut()
        {
            last.extend(c.to_lowercase());
        }
        before = c;
    }
    out.retain(|w| !w.is_empty());
    out
}

fn joined(name: &str) -> String {
    super::joined(name)
}

/// Whether a call's name says it asks somebody for a yes. `approve` alone may be the app's own business (approving an
/// expense), and `send_confirmation_email` tells somebody afterwards.
fn name_asks(object: &str, name: &str) -> bool {
    let last = joined(name);
    if matches!(last.as_str(), "interrupt" | "elicit") {
        return true;
    }
    let object = joined(object.rsplit('.').next().unwrap_or(object));
    if object == "confirm" && matches!(last.as_str(), "ask" | "prompt") {
        return true;
    }
    let words = words(name);
    let any = |of: &[&str]| words.iter().any(|w| of.contains(&w.as_str()));
    any(&[
        "approval",
        "approved",
        "confirm",
        "confirmed",
        "confirmation",
    ]) && !any(&["send", "sent", "email", "mail", "notify", "log", "message"])
        || match words.first().map(String::as_str) {
            // `ask_human`, `promptUser`.
            Some("ask" | "prompt") => any(&["user", "human", "person"]),
            // `get_user_input`: `get_user` alone looks one up.
            Some("get" | "request" | "read" | "wait") => {
                any(&["user", "human", "person"]) && any(&["input", "answer", "response"])
            }
            _ => false,
        }
}

static DELETING_SQL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\s*(delete\s+from|drop\s+(table|database|schema)|truncate\s+(table\s+)?\w)")
        .expect("compiles")
});

impl<'a> Reader<'a> {
    fn of(&self, node: Node) -> &'a str {
        node.utf8_text(self.text.as_bytes()).unwrap_or("")
    }

    fn field(&self, node: Node, field: &str) -> &'a str {
        node.child_by_field_name(field).map_or("", |n| self.of(n))
    }

    /// The object a call is made on, without spaces, and the name called: `("stripe.Refund", "create")`.
    fn called(&self, function: Node) -> (String, String) {
        match function.kind() {
            "attribute" | "member_expression" => {
                let (object, name) = if self.python {
                    ("object", "attribute")
                } else {
                    ("object", "property")
                };
                let object: String = self
                    .field(function, object)
                    .chars()
                    .filter(|c| !c.is_whitespace())
                    .collect();
                (object, self.field(function, name).to_owned())
            }
            "identifier" => (String::new(), self.of(function).to_owned()),
            "await_expression" | "parenthesized_expression" | "non_null_expression" => {
                children(function)
                    .first()
                    .map_or_else(Default::default, |inner| self.called(*inner))
            }
            _ => Default::default(),
        }
    }

    /// The call a node is, as the object, the name, and the arguments.
    fn call<'t>(&self, node: Node<'t>) -> Option<(String, String, Option<Node<'t>>)> {
        let function = match node.kind() {
            "call" | "call_expression" => node.child_by_field_name("function")?,
            "new_expression" => node.child_by_field_name("constructor")?,
            _ => return None,
        };
        let (object, name) = self.called(function);
        (!name.is_empty()).then(|| (object, name, node.child_by_field_name("arguments")))
    }

    /// The arguments given by their place, and those given by name: `func=delete_user`, or `{ execute }` in an object.
    fn arguments<'t>(
        &self,
        arguments: Option<Node<'t>>,
    ) -> (Vec<Node<'t>>, Vec<(String, Node<'t>)>) {
        let mut placed = Vec::new();
        let mut named = Vec::new();
        for argument in arguments.map(children).unwrap_or_default() {
            match argument.kind() {
                "keyword_argument" => {
                    if let Some(value) = argument.child_by_field_name("value") {
                        named.push((self.field(argument, "name").to_owned(), value));
                    }
                }
                "object" => named.extend(self.pairs(argument)),
                "comment" => {}
                _ => placed.push(argument),
            }
        }
        (placed, named)
    }

    /// What an object or a dictionary holds, by key. A method, and a name given alone, are held under their own names.
    fn pairs<'t>(&self, object: Node<'t>) -> Vec<(String, Node<'t>)> {
        children(object)
            .into_iter()
            .filter_map(|entry| match entry.kind() {
                "pair" => {
                    let key = self
                        .field(entry, "key")
                        .trim_matches(|c| matches!(c, '"' | '\'' | '`'));
                    Some((key.to_owned(), entry.child_by_field_name("value")?))
                }
                "method_definition" => Some((self.field(entry, "name").to_owned(), entry)),
                "shorthand_property_identifier" => Some((self.of(entry).to_owned(), entry)),
                _ => None,
            })
            .collect()
    }

    /// Whether a setting is on. One written as off, or as a function that always says no, asks nobody.
    fn is_on(&self, value: Node) -> bool {
        let text: String = self
            .of(value)
            .chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect();
        let bare = text.trim_matches(|c| matches!(c, '"' | '\'' | '`'));
        !matches!(
            bare,
            "false" | "none" | "null" | "undefined" | "never" | "[]" | "{}" | "()" | "0" | ""
        ) && !text.ends_with("=>false")
            && !(text.starts_with("lambda") && text.ends_with(":false"))
    }

    fn asks_by_setting(&self, named: &[(String, Node)]) -> bool {
        named.iter().any(|(name, value)| {
            ASKING_SETTINGS.contains(&joined(name).as_str()) && self.is_on(*value)
        })
    }

    /// Finds every function in the file, with the name it is known by, and what it imports.
    ///
    /// `within` is how many functions it is inside. What is in one is read as part of each around it, so one deeper
    /// than `INNERMOST` is read only that way, or a file of functions inside functions would take hours.
    fn functions(&mut self, node: Node, within: usize) {
        let function = is_function(node);
        if function && within < INNERMOST {
            let name = match node.child_by_field_name("name") {
                Some(name) => self.of(name).to_owned(),
                None => self.name_given(node),
            };
            let sounds_like_a_yes = node
                .child_by_field_name("parameters")
                .or_else(|| node.child_by_field_name("parameter"))
                .and_then(|p| {
                    self.of(p)
                        .split(|c: char| !c.is_alphanumeric() && c != '_')
                        .find(|word| {
                            words(word).iter().any(|w| {
                                matches!(
                                    w.as_str(),
                                    "confirm"
                                        | "confirmed"
                                        | "confirmation"
                                        | "approved"
                                        | "approval"
                                )
                            })
                        })
                        .map(str::to_owned)
                });
            let mut events = Vec::new();
            if let Some(body) = node.child_by_field_name("body") {
                let mut held = Scope::default();
                for (place, parameter) in parameters_of(node).into_iter().enumerate() {
                    self.hold_names(parameter, Theirs::place(place), &mut held);
                }
                self.events(body, false, &mut held, &mut events);
            }
            self.places.insert(node.id(), self.file.functions.len());
            self.file.functions.push(Function {
                name,
                parameters: parameters_of(node)
                    .into_iter()
                    .map(|p| self.parameter_name(p).to_owned())
                    .collect(),
                events,
                sounds_like_a_yes,
                runs_tool_calls: runs_tool_calls(self.of(node)),
            });
        }
        match node.kind() {
            "import_statement" | "import_from_statement" => self.import(node),
            "variable_declarator" if self.field(node, "value").contains("require(") => {
                if let Some(name) = node.child_by_field_name("name") {
                    self.import(name);
                }
            }
            "assignment" | "variable_declarator" => self.assigned(node),
            _ => {}
        }
        for child in children(node) {
            self.functions(child, within + usize::from(function));
        }
    }

    /// The name a function without one of its own is given: the variable, or the key, it is the value of.
    fn name_given(&self, node: Node) -> String {
        let Some(parent) = node.parent() else {
            return String::new();
        };
        match parent.kind() {
            "variable_declarator" => self.field(parent, "name"),
            "assignment" => self.field(parent, "left"),
            "pair" => self
                .field(parent, "key")
                .trim_matches(|c| matches!(c, '"' | '\'' | '`')),
            _ => "",
        }
        .to_owned()
    }

    fn import(&mut self, node: Node) {
        if matches!(
            node.kind(),
            "identifier" | "shorthand_property_identifier_pattern"
        ) {
            self.file.imports.insert(self.of(node).to_owned());
        }
        for child in children(node) {
            self.import(child);
        }
    }

    /// Keeps which variables hold an agent: `agent = Agent(...)`.
    fn assigned(&mut self, node: Node) {
        let (name, value) = if self.python {
            ("left", "right")
        } else {
            ("name", "value")
        };
        let Some(value) = node.child_by_field_name(value) else {
            return;
        };
        if let Some((_, called, _)) = self.call(value)
            && called.ends_with("Agent")
        {
            self.agents.insert(self.field(node, name).to_owned());
        }
    }

    /// What a piece of code does, in the order it does it: a call's own arguments first, since they are worked out
    /// before it. `outside` leaves out the functions in it, which are read on their own.
    fn events(&self, node: Node, outside: bool, held: &mut Scope<'a>, out: &mut Vec<Event>) {
        if is_function(node) {
            if outside {
                return;
            }
            // Its arguments are its own: a name used again outside it is another thing.
            let mark = held.before.len();
            for parameter in parameters_of(node) {
                self.hold_names(parameter, Theirs::ALL, held);
            }
            for child in children(node) {
                self.events(child, outside, held, out);
            }
            held.back_to(mark);
            // A function handed on is the app's, not something the model said.
            held.made.insert(node.id(), 0);
            return;
        }
        // What is gone through comes from where what it goes through does: `for path in paths`.
        let through = matches!(node.kind(), "for_statement" | "for_in_statement")
            .then(|| node.child_by_field_name("right"))
            .flatten();
        let mut made = match node.kind() {
            "identifier" | "shorthand_property_identifier" => {
                held.get(self.of(node)).map_or(0, |h| h.theirs.any)
            }
            _ => 0,
        };
        // `id` in `row.id` and `find(id=OLD)` is a name of the thing's own, whatever an argument is called.
        let only_a_name = match node.kind() {
            "attribute" => node.child_by_field_name("attribute"),
            "keyword_argument" => node.child_by_field_name("name"),
            _ => None,
        };
        for child in children(node) {
            if only_a_name == Some(child) {
                continue;
            }
            self.events(child, outside, held, out);
            let child_made = held.made.get(&child.id()).copied().unwrap_or(0);
            made |= child_made;
            if through == Some(child) {
                let argument = Held::argument(Theirs::at(child_made));
                held.set(self.field(node, "left"), argument);
            }
        }
        held.made.insert(node.id(), made);
        match node.kind() {
            "assignment" | "variable_declarator" => {
                let (name, value) = if self.python {
                    ("left", "right")
                } else {
                    ("name", "value")
                };
                if let Some(value) = node.child_by_field_name(value) {
                    let now = Held {
                        deletes: self.deletes(value, held),
                        theirs: self.theirs(value, held),
                    };
                    held.set(self.field(node, name), now);
                }
            }
            _ => {
                if let Some((object, name, arguments)) = self.call(node) {
                    out.push(self.event(node, object, name, arguments, held));
                }
            }
        }
    }

    fn event(
        &self,
        node: Node,
        object: String,
        name: String,
        arguments: Option<Node>,
        held: &Scope,
    ) -> Event {
        // `sql`DELETE ...``: the text is where the arguments would be.
        let given = match arguments {
            Some(text) if text.kind() == "template_string" => vec![text],
            _ => self.arguments(arguments).0,
        };
        if let Some(kind) = self.kind(&object, &name, &given, held) {
            let theirs = match kind {
                Kind::Command => given.first().map_or(0, |a| self.program_from(*a, held)),
                _ => self.made_from(node, held),
            };
            let only_from_arguments = kind == Kind::Command
                || (kind == Kind::Delete && self.is_file_delete(&object.to_lowercase(), &name));
            let from = object
                .split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '.' | '$'))
                .next()
                .unwrap_or("");
            let call = match from.trim_matches('.') {
                "" => name,
                from if from.len() == object.len() => format!("{from}.{name}"),
                from => format!("{from}...{name}"),
            };
            return Event::Acts(Act {
                kind,
                call,
                line: line(node),
                theirs,
                only_from_arguments,
            });
        }
        // `input("Send it? ")` at a terminal, in Python alone: a page's `input` is a box. One the code named itself is not
        // Python's.
        let at_a_terminal = self.python
            && object.is_empty()
            && name == "input"
            && held.get("input").is_none()
            && !self.file.imports.contains("input");
        if name_asks(&object, &name) || at_a_terminal {
            return Event::Asks {
                object,
                name,
                line: line(node),
            };
        }
        Event::Calls {
            object,
            name,
            passes: self.passes(arguments, held),
        }
    }

    fn passes(&self, arguments: Option<Node>, held: &Scope) -> Vec<Passed> {
        let mut place = 0;
        arguments
            .map(children)
            .unwrap_or_default()
            .into_iter()
            .filter(|argument| argument.kind() != "comment")
            .map(|argument| {
                let (to, value) = match argument.kind() {
                    "keyword_argument" => (
                        To::Name(self.field(argument, "name").to_owned()),
                        argument.child_by_field_name("value").unwrap_or(argument),
                    ),
                    "list_splat" | "dictionary_splat" | "spread_element" => {
                        (To::From(place), argument)
                    }
                    _ => {
                        place += 1;
                        (To::Place(place - 1), argument)
                    }
                };
                Passed {
                    to,
                    theirs: self.theirs(value, held),
                }
            })
            .collect()
    }

    /// The name an argument is written with, past its type and what it is when it is left out.
    fn parameter_name(&self, parameter: Node) -> &'a str {
        match inner_parameter(parameter) {
            Some(inner) => self.parameter_name(inner),
            None => self.of(parameter),
        }
    }

    /// Holds every name in one of a function's arguments, all as made from it: `{ id, name }` is two.
    fn hold_names(&self, node: Node, theirs: Theirs, held: &mut Scope<'a>) {
        if let Some(inner) = inner_parameter(node) {
            return self.hold_names(inner, theirs, held);
        }
        if matches!(
            node.kind(),
            "identifier" | "shorthand_property_identifier_pattern"
        ) && !NOT_THE_MODELS.contains(&self.of(node))
        {
            held.set(self.of(node), Held::argument(theirs));
        }
        for child in children(node) {
            self.hold_names(child, theirs, held);
        }
    }

    fn theirs(&self, node: Node, held: &Scope) -> Theirs {
        Theirs {
            any: self.made_from(node, held),
            program: self.program_from(node, held),
        }
    }

    /// The function's arguments that anything in a piece of code already gone through is made from.
    fn made_from(&self, node: Node, held: &Scope) -> u64 {
        held.made.get(&node.id()).copied().unwrap_or(0)
    }

    /// The function's arguments that say which program a command runs: the first of a list, or the start of a line of
    /// text.
    fn program_from(&self, node: Node, held: &Scope) -> u64 {
        if self.is_fixed(node) {
            return 0;
        }
        match node.kind() {
            "list" | "array" | "tuple" | "parenthesized_expression" => children(node)
                .first()
                .map_or(0, |n| self.program_from(*n, held)),
            "binary_operator" | "binary_expression" => node
                .child_by_field_name("left")
                .map_or(0, |n| self.program_from(n, held)),
            "identifier" => held.get(self.of(node)).map_or(0, |h| h.theirs.program),
            _ => self.made_from(node, held),
        }
    }

    /// The serious action a call is, if it is one.
    fn kind(&self, object: &str, name: &str, given: &[Node], held: &Scope) -> Option<Kind> {
        let on = object.to_lowercase();
        let file_has = |words: &[&str]| words.iter().any(|w| self.libraries.contains(w));
        let sends = match name {
            "sendmail" | "sendMail" | "send_mass_mail" | "chat_postMessage" => true,
            "send_mail" => file_has(&["django"]),
            "send_email" | "sendEmail" => on.contains("ses") || on.contains("client"),
            "send_message" => file_has(&["smtplib"]),
            "postMessage" => on.ends_with("chat"),
            "send" => {
                file_has(&[
                    "sendgrid",
                    "resend",
                    "postmark",
                    "mailgun",
                    "yagmail",
                    "nodemailer",
                ]) && ["sg", "resend", "mail", "postmark", "yag"]
                    .iter()
                    .any(|w| on.contains(w))
            }
            "create" => {
                on.ends_with("messages") && file_has(&["twilio"]) && !on.contains("anthropic")
            }
            _ => false,
        };
        if sends {
            return Some(Kind::Message);
        }
        let moves = matches!(
            name,
            "create" | "confirm" | "capture" | "pay" | "createReversal"
        ) && on.contains("stripe")
            && [
                "charge",
                "paymentintent",
                "refund",
                "transfer",
                "payout",
                "invoice",
            ]
            .iter()
            .any(|w| joined(&on).contains(w));
        if moves {
            return Some(Kind::Money);
        }
        if self.is_delete(&on, name, given, held) {
            return Some(Kind::Delete);
        }
        let runs = match (on.as_str(), name) {
            ("os", "system" | "popen") => true,
            ("subprocess", "run" | "call" | "Popen" | "check_output" | "check_call") => true,
            ("asyncio", "create_subprocess_shell" | "create_subprocess_exec") => true,
            ("", "exec" | "eval") if self.python => true,
            (
                "" | "child_process" | "cp",
                "exec" | "execSync" | "execAsync" | "spawn" | "spawnSync" | "execFile"
                | "execFileSync",
            ) if !self.python => file_has(&["child_process"]),
            ("", "eval") => true,
            _ => false,
        };
        runs.then_some(Kind::Command)
    }

    /// Whether a call deletes a file or a folder, by its name.
    fn is_file_delete(&self, on: &str, name: &str) -> bool {
        match (on, name) {
            ("os", "remove" | "unlink" | "removedirs" | "rmdir") | ("shutil", "rmtree") => {
                self.python
            }
            (_, "unlink") if self.python => true,
            (
                "fs" | "fs.promises" | "fsp",
                "unlink" | "unlinkSync" | "rm" | "rmSync" | "rmdir" | "rmdirSync",
            ) => !self.python,
            _ => false,
        }
    }

    fn is_delete(&self, on: &str, name: &str, given: &[Node], held: &Scope) -> bool {
        if self.is_file_delete(on, name) {
            // A file it is done with: `os.remove(tmp_path)`.
            let passing = |text: &str| text.contains("tmp") || text.contains("temp");
            return !passing(on)
                && !given
                    .first()
                    .is_some_and(|node| passing(&self.of(*node).to_lowercase()));
        }
        let first = on.split(['.', '(']).next().unwrap_or("");
        let record = match name {
            "delete" if self.python => {
                on.contains(".objects.")
                    || on.contains(".query.")
                    || on.contains(".query(")
                    || matches!(on.rsplit('.').next(), Some("session" | "db_session"))
                    || (on.contains(".table(") || on.contains(".from_("))
            }
            "delete" | "deleteMany" => {
                matches!(first, "prisma" | "db" | "tx" | "supabase" | "knex")
                    || on.contains(".prisma.")
                    || on.contains(".from(")
                    || name == "deleteMany"
            }
            "delete_one"
            | "delete_many"
            | "deleteOne"
            | "findByIdAndDelete"
            | "findOneAndDelete"
            | "find_one_and_delete"
            | "drop_collection"
            | "drop_table" => true,
            "destroy" => !self.python && self.libraries.contains("sequelize"),
            _ => false,
        };
        let runs_sql = matches!(
            joined(name).trim_start_matches('$'),
            "execute"
                | "executemany"
                | "executescript"
                | "executeraw"
                | "executerawunsafe"
                | "queryrawunsafe"
                | "query"
                | "queryraw"
                | "run"
                | "exec"
                | "prepare"
                | "raw"
                | "text"
                | "sql"
                | "unsafe"
        );
        record || (runs_sql && given.first().is_some_and(|a| self.deletes(*a, held)))
    }

    /// The text a string starts with, or what a string put together starts with.
    fn starts(&self, node: Node) -> Option<&'a str> {
        match node.kind() {
            "string" | "template_string" => {
                let text = self
                    .of(node)
                    .trim_start_matches(|c: char| c.is_ascii_alphabetic());
                Some(text.trim_start_matches(['"', '\'', '`']))
            }
            "concatenated_string" | "parenthesized_expression" => {
                children(node).first().and_then(|n| self.starts(*n))
            }
            "binary_operator" | "binary_expression" => {
                self.starts(node.child_by_field_name("left")?)
            }
            _ => None,
        }
    }

    fn deletes(&self, node: Node, held: &Scope) -> bool {
        match self.starts(node) {
            Some(text) => DELETING_SQL.is_match(text),
            None => held.get(self.of(node)).is_some_and(|h| h.deletes),
        }
    }

    /// Whether the program a command runs is written out, so the model can choose what it is given and not what it is.
    fn is_fixed(&self, node: Node) -> bool {
        self.starts(node).is_some_and(|text| {
            text.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '/' | '.'))
        })
    }

    /// Finds the tools the file gives a model, and what else in it asks a person.
    fn tools(&mut self, node: Node) {
        match node.kind() {
            "decorated_definition" => self.decorated(node),
            "class_definition" | "class_declaration" => self.class(node),
            "dictionary" | "object" => self.described(node),
            _ => {}
        }
        if let Some((object, name, arguments)) = self.call(node) {
            self.made(node, &object, &name, arguments);
        }
        self.pause(node);
        self.listed(node);
        for child in children(node) {
            self.tools(child);
        }
    }

    /// Whether a decorator or a call by this name makes a tool. One on an MCP server makes it for somebody else's agent.
    fn makes_a_tool(&self, object: &str, name: &str) -> bool {
        let known = TOOL_MAKERS.contains(&joined(name).as_str());
        let last = object.rsplit('.').next().unwrap_or(object);
        let of_an_agent = self.agents.contains(object) || joined(last).ends_with("agent");
        let own = object.is_empty()
            || matches!(
                joined(name).as_str(),
                "registerforllm" | "registerforexecution"
            )
            || matches!(
                joined(last).as_str(),
                "structuredtool" | "functiontool" | "tool" | "agents"
            )
            || of_an_agent;
        known && own
    }

    fn decorated(&mut self, node: Node) {
        let Some(definition) = node.child_by_field_name("definition") else {
            return;
        };
        let Some(place) = self.places.get(&definition.id()).copied() else {
            return;
        };
        let mut is_tool = false;
        let mut approved = false;
        for decorator in children(node) {
            if decorator.kind() != "decorator" {
                continue;
            }
            let Some(inner) = children(decorator).first().copied() else {
                continue;
            };
            let (object, name, named) = match self.call(inner) {
                Some((object, name, arguments)) => (object, name, self.arguments(arguments).1),
                None => {
                    let (object, name) = self.called(inner);
                    (object, name, Vec::new())
                }
            };
            is_tool |= self.makes_a_tool(&object, &name);
            approved |= self.asks_by_setting(&named);
        }
        if is_tool {
            self.file.tools.push(Tool {
                name: None,
                line: line(definition),
                given: Given::Function(place),
                approved,
            });
        }
    }

    /// A class that is a tool, by the class it is made from: the method that runs it.
    fn class(&mut self, node: Node) {
        let from = match node.child_by_field_name("superclasses") {
            Some(from) => self.of(from),
            None => children(node)
                .into_iter()
                .find(|n| n.kind() == "class_heritage")
                .map_or("", |n| self.of(n)),
        };
        let is_tool = from
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|name| {
                matches!(
                    name,
                    "BaseTool" | "Tool" | "StructuredTool" | "FunctionTool"
                )
            });
        let Some(body) = node.child_by_field_name("body").filter(|_| is_tool) else {
            return;
        };
        let name = self.field(node, "name").to_owned();
        let members = children(body);
        let approved = members.iter().any(|member| {
            let setting = if member.kind() == "expression_statement" {
                children(*member).first().copied()
            } else {
                Some(*member)
            };
            setting.is_some_and(|s| {
                let named = ["left", "name", "property"]
                    .iter()
                    .map(|f| self.field(s, f))
                    .find(|n| !n.is_empty())
                    .unwrap_or("");
                let value = s
                    .child_by_field_name("right")
                    .or_else(|| s.child_by_field_name("value"));
                ASKING_SETTINGS.contains(&joined(named).as_str())
                    && value.is_some_and(|v| self.is_on(v))
            })
        });
        for member in members {
            let member = member.child_by_field_name("definition").unwrap_or(member);
            if let Some(place) = self.places.get(&member.id())
                && RUNS.contains(&self.field(member, "name"))
            {
                self.file.tools.push(Tool {
                    name: Some(name.clone()),
                    line: line(node),
                    given: Given::Function(*place),
                    approved,
                });
            }
        }
    }

    /// A call that makes a tool of a function: `tool({ execute })`, `StructuredTool.from_function(delete_user)`.
    fn made(&mut self, node: Node, object: &str, name: &str, arguments: Option<Node>) {
        if !self.makes_a_tool(object, name)
            || node.parent().is_some_and(|p| p.kind() == "decorator")
        {
            return;
        }
        let (placed, named) = self.arguments(arguments);
        let approved = self.asks_by_setting(&named);
        let called = named
            .iter()
            .find(|(key, value)| key == "name" && value.kind() == "string")
            .map(|(_, value)| {
                self.of(*value)
                    .trim_matches(|c| matches!(c, '"' | '\'' | '`'))
                    .to_owned()
            })
            .filter(|name| is_plain(name))
            .or_else(|| Some(self.name_given(node)).filter(|name| is_plain(name)));
        let runs = named
            .iter()
            .filter(|(key, _)| RUNS.contains(&key.as_str()))
            .map(|(_, value)| *value)
            .chain(placed);
        for value in runs {
            let given = if let Some(place) = self.places.get(&value.id()) {
                Given::Function(*place)
            } else if let Some(function) = self.names_a_function(value) {
                Given::Named(function)
            } else {
                continue;
            };
            self.file.tools.push(Tool {
                name: called.clone(),
                line: line(node),
                given,
                approved,
            });
        }
    }

    /// The function a value names: `delete_user`, or `self.delete_user`, a method beside it.
    fn names_a_function(&self, value: Node) -> Option<String> {
        match value.kind() {
            "identifier" | "shorthand_property_identifier" => Some(self.of(value).to_owned()),
            "attribute" | "member_expression" => {
                let (object, name) = self.called(value);
                matches!(object.as_str(), "self" | "this" | "cls").then_some(name)
            }
            _ => None,
        }
    }

    /// Functions given in a list of tools: `Agent(tools=[delete_user])`, `bind_tools([delete_user])`, `tools = [...]`.
    fn listed(&mut self, node: Node) {
        let list = match node.kind() {
            "keyword_argument" if matches!(self.field(node, "name"), "tools" | "functions") => {
                node.child_by_field_name("value")
            }
            "pair" if self.field(node, "key") == "tools" => node.child_by_field_name("value"),
            "assignment" if joined(self.field(node, "left")).ends_with("tools") => {
                node.child_by_field_name("right")
            }
            "variable_declarator" if joined(self.field(node, "name")).ends_with("tools") => {
                node.child_by_field_name("value")
            }
            _ => self
                .call(node)
                .filter(|(_, name, _)| joined(name) == "bindtools")
                .and_then(|(_, _, arguments)| self.arguments(arguments).0.first().copied()),
        };
        let Some(list) = list.filter(|l| matches!(l.kind(), "list" | "array")) else {
            return;
        };
        for item in children(list) {
            if let Some(function) = self.names_a_function(item) {
                self.file.tools.push(Tool {
                    name: None,
                    line: line(item),
                    given: Given::Named(function),
                    approved: false,
                });
            }
        }
    }

    /// A tool described to the model by hand, `{"name": "delete_user", "parameters": {...}}`, and a table that says
    /// which function a name runs. MCP's own word for the arguments, `inputSchema`, is not read: see `ai_actions`.
    fn described(&mut self, node: Node) {
        let pairs = self.pairs(node);
        for (key, value) in &pairs {
            if value.kind() == "identifier" && is_plain(key) {
                self.file
                    .table
                    .insert(key.clone(), self.of(*value).to_owned());
            }
        }
        if !pairs
            .iter()
            .any(|(key, _)| matches!(key.as_str(), "parameters" | "input_schema"))
        {
            return;
        }
        let Some((_, name)) = pairs
            .iter()
            .find(|(key, value)| key == "name" && value.kind() == "string")
        else {
            return;
        };
        let name = self
            .of(*name)
            .trim_matches(|c| matches!(c, '"' | '\'' | '`'));
        if is_plain(name) {
            self.file.tools.push(Tool {
                name: Some(name.to_owned()),
                line: line(node),
                given: Given::Described(name.to_owned()),
                approved: self.asks_by_setting(&pairs),
            });
        }
    }

    /// A setting, or a part added to an agent, that pauses it for a person before its tools run.
    fn pause(&mut self, node: Node) {
        let (name, value) = match node.kind() {
            "keyword_argument" => (self.field(node, "name"), node.child_by_field_name("value")),
            "pair" => (self.field(node, "key"), node.child_by_field_name("value")),
            _ => {
                // `cliHumanInputEvent.with(...)` names the event in what it is called on.
                if let Some((object, name, _)) = self.call(node)
                    && [joined(&object), joined(&name)]
                        .iter()
                        .any(|called| PAUSING_CALLS.iter().any(|pause| called.ends_with(pause)))
                {
                    self.file.pauses.push(line(node));
                }
                return;
            }
        };
        if PAUSING_SETTINGS.contains(&joined(name).as_str()) && value.is_some_and(|v| self.is_on(v))
        {
            self.file.pauses.push(line(node));
        }
    }
}

/// Whether a name is one word of code, so that it can be shown as it is.
fn is_plain(name: &str) -> bool {
    (1..=80).contains(&name.len())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '$'))
}
