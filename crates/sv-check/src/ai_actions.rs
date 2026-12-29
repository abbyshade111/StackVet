//! C9.2.1: a tool the app gives its AI model that does something serious with nobody asked first (backlog 0895).
//!
//! C9.2.1 asks that "the agent runtime blocks execution of privileged, high-impact, or irreversible actions until
//! explicit human approval is received and verified". This reads the functions the app hands its model as tools, in
//! Python, JavaScript, and TypeScript, and finds each one that sends a message, moves money, deletes something, or runs
//! a command decided while it runs, when nothing in the tool, or in the app's functions it calls, asks a person before
//! that.
//!
//! # It finds, and never credits
//!
//! A pause in the code may be skipped, answered by the wrong person, or not checked, so one that is there is no
//! evidence that C9.2.1 is met, and a tool in no shape this knows is not seen. Finding nothing says nothing.
//!
//! # What asks a person, and what only looks as if it does
//!
//! - The setting a library has for it (`needs_approval`, `requires_confirmation`), unless it is turned off.
//! - A call before the action whose name says it asks for an approval or a confirmation, or LangGraph's `interrupt`. Not
//!   one of the app's own functions that calls nothing, since `return True` asks nobody, nor a call that *sends* a
//!   confirmation.
//! - Never a `confirmed` argument of the tool: the model fills that in itself.
//!
//! When the app pauses for a person somewhere else (`interrupt_before`, or a call that asks, in the code that runs
//! the model's tool calls), which tools that covers is not read, so those tools are said to be not assessed.
//!
//! # What it leaves out
//!
//! A tool offered over MCP is run for somebody else's agent, which is what has to ask, so an MCP server's tools are not
//! read. Nor is a call through an object of the app's own (`service.delete_user()`) followed: which class it is of is
//! not known from the text.

mod source;

use crate::config::ConfigReport;
use crate::finding::{Confidence, Finding, Location, Severity};
use source::{Act, Event, File, Given, Kind, Theirs};
use std::collections::{BTreeMap, BTreeSet};
use sv_scan::files::Listing;

pub const ACTS_UNASKED: &str = "ast.ai-tool-acts-unasked";

/// How many of the app's own functions are followed from a tool, one calling the next: the tool, what it calls, and
/// what that calls. Further down, what is found is mostly an app's own housekeeping.
const DEEPEST: usize = 2;

/// How deep `reach` goes: deep enough for any app, and no deeper than the stack allows.
const FAR: usize = 64;

/// How many tools a not-assessed line names before it counts the rest.
const NAMED: usize = 4;

/// What a file that gives a model tools says somewhere. An app with none of these is not parsed.
const SIGNS: &[&str] = &["tool", "function_call", "functioncall"];

/// Reads the app's own files, not counting test code, and reports each tool that acts with nobody asked.
pub fn check(listing: &Listing, report: &mut ConfigReport) {
    let mut texts = Vec::new();
    for entry in listing.app_files() {
        let Some(language) = entry.language else {
            continue;
        };
        let key = match language {
            "python" => "python",
            "javascript" => "javascript",
            "typescript" if entry.relative.to_lowercase().ends_with(".tsx") => "tsx",
            "typescript" => "typescript",
            _ => continue,
        };
        if listing.is_test_code(&entry.relative) {
            continue;
        }
        if let Ok(text) = entry.read_text() {
            texts.push((key, entry.relative.clone(), text));
        }
    }
    let signed = texts.iter().any(|(_, _, text)| {
        let lower = text.to_lowercase();
        SIGNS.iter().any(|sign| lower.contains(sign))
    });
    if !signed {
        return;
    }
    let app = App::of(read_each(&texts));
    let (unasked, asked_at) = app.unasked();
    match asked_at {
        None => report.findings.extend(unasked.iter().map(finding)),
        Some(at) if !unasked.is_empty() => report
            .not_assessed
            .push((ACTS_UNASKED.to_owned(), not_assessed(&unasked, &at))),
        Some(_) => {}
    }
}

/// Reads every file, on one thread per core: a large app has more than a thousand. They come back in the order given.
///
/// This thread reads too, so one that cannot be started only makes it slower. Each has the stack the rest of
/// `sv` reads files on (`sv_frameworks::deep_stack`): the usual one holds the deepest file that is parsed, and barely.
fn read_each(texts: &[(&str, String, String)]) -> Vec<File> {
    let more = std::thread::available_parallelism().map_or(0, |n| n.get() - 1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let some = || {
        let mut mine = Vec::new();
        loop {
            let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let Some((key, name, text)) = texts.get(at) else {
                return mine;
            };
            mine.extend(source::read(key, name, text).map(|file| (at, file)));
        }
    };
    let mut read: Vec<(usize, File)> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..more)
            .map_while(|_| {
                std::thread::Builder::new()
                    .stack_size(sv_frameworks::deep_stack::SIZE)
                    .spawn_scoped(scope, some)
                    .ok()
            })
            .collect();
        let mut read = some();
        for handle in handles {
            // A thread that panicked passes its panic on, rather than its files going missing without a word.
            read.extend(
                handle
                    .join()
                    .unwrap_or_else(|e| std::panic::resume_unwind(e)),
            );
        }
        read
    });
    read.sort_by_key(|(at, _)| *at);
    read.into_iter().map(|(_, file)| file).collect()
}

/// A tool that does something serious, with nothing asking a person before it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Unasked {
    tool: String,
    file: String,
    line: usize,
    act: Act,
    /// Where the action is.
    act_file: String,
    /// An argument of the tool that sounds like a person's yes, and is the model's.
    sounds_like_a_yes: Option<String>,
}

/// What following a function came to, whichever its code reaches first.
enum First {
    Asked,
    Acted(usize, Act),
}

/// The app's files, with where each function is.
struct App {
    files: Vec<File>,
    /// A function's name, for each of the two families of language, to its places as `(file, function)`.
    named: BTreeMap<(bool, String), Vec<(usize, usize)>>,
}

impl App {
    fn of(files: Vec<File>) -> App {
        let mut named: BTreeMap<(bool, String), Vec<(usize, usize)>> = BTreeMap::new();
        for (f, file) in files.iter().enumerate() {
            for (i, function) in file.functions.iter().enumerate() {
                if !function.name.is_empty() {
                    named
                        .entry((file.python, function.name.clone()))
                        .or_default()
                        .push((f, i));
                }
            }
        }
        App { files, named }
    }

    /// The function a call in `file` reaches, when the text says which one: one in the same file, or the only one of
    /// that name in the app when the file imports it.
    fn resolve(&self, file: usize, object: &str, name: &str) -> Option<(usize, usize)> {
        let at = &self.files[file];
        let all = self.named.get(&(at.python, name.to_owned()))?;
        let here = all.iter().find(|(f, _)| *f == file);
        match object {
            "" => {
                if let Some(here) = here {
                    return Some(*here);
                }
                at.imports.contains(name).then_some(())?;
                match all.as_slice() {
                    [one] => Some(*one),
                    _ => None,
                }
            }
            "self" | "this" | "cls" => here.copied(),
            // `mailer.send_invoice()`, when `mailer` is imported and is the name of a file that has it.
            module => {
                at.imports.contains(module).then_some(())?;
                let mut in_module = all.iter().filter(|(f, _)| {
                    let path = &self.files[*f].name;
                    let base = path.rsplit('/').next().unwrap_or(path);
                    base.split('.').next() == Some(module)
                });
                let one = in_module.next()?;
                in_module.next().is_none().then_some(*one)
            }
        }
    }

    /// What a function does first: ask a person, or one of the actions this looks for.
    ///
    /// `given` is which of its arguments what the model chose reaches. An action on something else is counted only in
    /// the tool itself, and clearing up a file or starting a program not even there.
    fn first(
        &self,
        place: (usize, usize),
        depth: usize,
        given: Theirs,
        seen: &mut BTreeSet<((usize, usize), Theirs)>,
    ) -> Option<First> {
        if depth > DEEPEST || !seen.insert((place, given)) {
            return None;
        }
        let (file, function) = place;
        for event in &self.files[file].functions[function].events {
            match event {
                Event::Acts(act) => {
                    // A file deleted two calls down is mostly an app clearing up after itself.
                    let reaches = match act.kind {
                        Kind::Command => given.program,
                        _ => given.any,
                    };
                    let chosen =
                        reaches & act.theirs != 0 && (depth < DEEPEST || !act.only_from_arguments);
                    let always = matches!(act.kind, Kind::Message | Kind::Money);
                    if chosen || always || (depth == 0 && !act.only_from_arguments) {
                        return Some(First::Acted(file, act.clone()));
                    }
                }
                Event::Asks { object, name, .. } => {
                    if self.really_asks(file, object, name) {
                        return Some(First::Asked);
                    }
                }
                Event::Calls {
                    object,
                    name,
                    passes,
                } => {
                    let Some(next) = self.resolve(file, object, name) else {
                        continue;
                    };
                    let parameters = &self.files[next.0].functions[next.1].parameters;
                    let on = given.passed_on(passes, parameters);
                    if let Some(first) = self.first(next, depth + 1, on, seen) {
                        return Some(first);
                    }
                }
            }
        }
        None
    }

    /// Every function a tool may run, however far down.
    fn reach(&self, place: (usize, usize), depth: usize, all: &mut BTreeSet<(usize, usize)>) {
        if depth > FAR || !all.insert(place) {
            return;
        }
        for event in &self.files[place.0].functions[place.1].events {
            if let Event::Calls { object, name, .. } | Event::Asks { object, name, .. } = event
                && let Some(next) = self.resolve(place.0, object, name)
            {
                self.reach(next, depth + 1, all);
            }
        }
    }

    /// Whether a call that says it asks could: one of the app's own functions that calls nothing cannot.
    fn really_asks(&self, file: usize, object: &str, name: &str) -> bool {
        self.resolve(file, object, name)
            .is_none_or(|(f, i)| !self.files[f].functions[i].events.is_empty())
    }

    /// Every tool that acts unasked, in file and line order, and where the app asks a person outside its tools.
    fn unasked(&self) -> (Vec<Unasked>, Option<String>) {
        let mut out = Vec::new();
        let mut in_tools = BTreeSet::new();
        for (place, tool, line) in self.tools() {
            let (f, i) = place.function;
            let mut seen = BTreeSet::new();
            let first = self.first((f, i), 0, Theirs::ALL, &mut seen);
            self.reach((f, i), 0, &mut in_tools);
            if place.approved {
                continue;
            }
            if let Some(First::Acted(act_file, act)) = first {
                out.push(Unasked {
                    tool,
                    file: self.files[place.file].name.clone(),
                    line,
                    act,
                    act_file: self.files[act_file].name.clone(),
                    sounds_like_a_yes: self.files[f].functions[i].sounds_like_a_yes.clone(),
                });
            }
        }
        out.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        let asked_at = self.asked_outside(&in_tools);
        (out, asked_at)
    }

    /// The tools, each once, with the function it runs. A tool given in two ways is approved when either says so.
    fn tools(&self) -> Vec<(Placed, String, usize)> {
        let mut found: BTreeMap<(usize, usize), (Placed, String, usize)> = BTreeMap::new();
        for (f, file) in self.files.iter().enumerate() {
            for tool in &file.tools {
                let function = match &tool.given {
                    Given::Function(i) => Some((f, *i)),
                    Given::Named(name) => self.resolve(f, "", name),
                    Given::Described(name) => self.described(f, name),
                };
                let Some(function) = function else {
                    continue;
                };
                let name = match &tool.name {
                    Some(name) => name.clone(),
                    None => self.files[function.0].functions[function.1].name.clone(),
                };
                let placed = Placed {
                    function,
                    file: f,
                    approved: tool.approved,
                };
                found
                    .entry(function)
                    .and_modify(|(kept, _, _)| kept.approved |= tool.approved)
                    .or_insert((placed, name, tool.line));
            }
        }
        found.into_values().collect()
    }

    /// The function a described tool runs, `delete_user` in the list the model is sent: one of that name, however its
    /// words are joined, in the same file first, or the one a table in the app names for it.
    fn described(&self, file: usize, name: &str) -> Option<(usize, usize)> {
        let python = self.files[file].python;
        let plain = joined(name);
        let same: Vec<(usize, usize)> = self
            .named
            .iter()
            .filter(|((language, known), _)| *language == python && joined(known) == plain)
            .flat_map(|(_, places)| places.iter().copied())
            .collect();
        if let Some(here) = same.iter().find(|(f, _)| *f == file) {
            return Some(*here);
        }
        if let [one] = same.as_slice() {
            return Some(*one);
        }
        self.files
            .iter()
            .enumerate()
            .filter(|(_, other)| other.python == python)
            .find_map(|(f, other)| {
                let function = other.table.get(name)?;
                self.resolve(f, "", function)
            })
    }

    /// Where the app asks a person outside its tools, as `file:line`: a setting that pauses an agent before its tools
    /// run, or a call that asks in the code that runs the model's tool calls, or in what that code calls.
    fn asked_outside(&self, in_tools: &BTreeSet<(usize, usize)>) -> Option<String> {
        let paused = self.files.iter().find_map(|file| {
            let line = file.pauses.first()?;
            Some(format!("{}:{line}", file.name))
        });
        if paused.is_some() {
            return paused;
        }
        let mut running = BTreeSet::new();
        for (f, file) in self.files.iter().enumerate() {
            for (i, function) in file.functions.iter().enumerate() {
                if function.runs_tool_calls {
                    self.reach((f, i), 0, &mut running);
                }
            }
        }
        running.difference(in_tools).find_map(|(f, i)| {
            let file = &self.files[*f];
            file.functions[*i]
                .events
                .iter()
                .find_map(|event| match event {
                    Event::Asks { object, name, line } if self.really_asks(*f, object, name) => {
                        Some(format!("{}:{line}", file.name))
                    }
                    _ => None,
                })
        })
    }
}

/// A tool with the function it runs, the file it is given in, and whether a setting on it asks a person.
struct Placed {
    function: (usize, usize),
    file: usize,
    approved: bool,
}

/// A name with its words run together, so `delete_user` and `deleteUser` are one.
fn joined(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

fn finding(unasked: &Unasked) -> Finding {
    let Unasked {
        tool,
        file,
        line,
        act,
        act_file,
        sounds_like_a_yes,
    } = unasked;
    let not_a_yes = sounds_like_a_yes.as_ref().map_or_else(String::new, |name| {
        format!(
            " Its `{name}` argument is not a person's yes: the model fills in a tool's arguments itself, so it can say \
             yes on its own."
        )
    });
    let found = crate::finding::found(Finding {
        evidence: Vec::new(),
        also_reported_by: Vec::new(),
        fingerprint: String::new(),
        earlier_fingerprints: Vec::new(),
        marked_test_code: false,
        bundled_library: None,
        outranked: None,
        also_on_this_line: Vec::new(),
        vulnerability: None,
        help_uri: None,
        rule_id: ACTS_UNASKED.into(),
        title: "The AI can do something serious with nobody asked first".into(),
        severity: Severity::Medium,
        confidence: Confidence::Medium,
        location: Location {
            file: file.clone(),
            line: *line,
        },
        secret: None,
        requirement_ids: vec!["C9.2.1".into()],
        cwe: vec!["CWE-841".into()],
        description: format!(
            "The app gives its AI model the tool `{tool}`, which {} (`{}`, at {act_file}:{}). StackVet found nothing in \
             the tool, or in the app's own functions it calls, that asks a person before that.{not_a_yes} If the app asks \
             somewhere StackVet does not read, such as a page that holds the action until somebody presses a button, \
             say so in `sv review`.",
            act.kind.does(),
            act.call,
            act.line
        ),
        impact: "A model can be talked into using a tool by anything it reads: a message, a web page, a file, or an \
                 email. It can also just be wrong. Whatever this tool does then happens for real, and may not be \
                 possible to undo."
            .into(),
        fix: "Have the app stop before the action, show a person exactly what is about to happen, and go on only after \
              they say yes. Check that yes in the app's own code, not in the model's words. Several AI libraries have a \
              setting for it, such as `needs_approval` in the OpenAI Agents SDK, `needsApproval` in the Vercel AI SDK, \
              and `interrupt` in LangGraph."
            .into(),
    });
    crate::finding::about(found, &format!("`{tool}`"))
}

/// What is said when the app does ask a person somewhere, and whether it covers these tools is not read.
fn not_assessed(unasked: &[Unasked], at: &str) -> String {
    let mut named: Vec<String> = unasked
        .iter()
        .take(NAMED)
        .map(|u| format!("`{}` ({}:{})", u.tool, u.file, u.line))
        .collect();
    if let Some(more) = unasked.len().checked_sub(NAMED).filter(|n| *n > 0) {
        named.push(format!("{more} more"));
    }
    format!(
        "Whether a person is asked before each serious thing the app's AI can do: the app pauses for a person at {at}, \
         and StackVet does not read which tools that covers. Try each of these by hand, and see that nothing happens \
         until somebody says yes: {}.",
        crate::ast::and_list(&named)
    )
}

#[cfg(test)]
mod tests;
