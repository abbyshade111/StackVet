//! The chain a line of a record carries, by the one name it has in each of them (the hook record, the pass-through's,
//! and the build-loop record). Always over the line as it was parsed, and never over a type it was read into: what the
//! type has no name for would be gone, and the line would not check out (backlog 0922).

use serde_json::Value;

const CHAIN: &str = "chain";

/// Takes the chain out of `line`, which is then what the chain is over.
pub(crate) fn take(line: &mut Value) -> Option<String> {
    match line.as_object_mut()?.remove(CHAIN) {
        Some(Value::String(chain)) => Some(chain),
        _ => None,
    }
}

/// Gives `line` its chain.
pub(crate) fn give(line: &mut Value, chain: String) {
    if let Some(fields) = line.as_object_mut() {
        fields.insert(CHAIN.to_owned(), Value::String(chain));
    }
}

/// The chain of the last line of `text` that carries one.
pub(crate) fn last_in(text: &str) -> Option<String> {
    text.lines().rev().find_map(on)
}

/// Each line of `text` that carries a chain, by its place counted from 0, with that chain.
pub(crate) fn each_in(text: &str) -> impl Iterator<Item = (usize, String)> + '_ {
    text.lines()
        .enumerate()
        .filter_map(|(at, raw)| Some((at, on(raw)?)))
}

/// The chain the line `raw` carries; `None` for one that carries none, or is not JSON.
fn on(raw: &str) -> Option<String> {
    take(&mut serde_json::from_str(raw).ok()?)
}
