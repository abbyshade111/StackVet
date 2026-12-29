//! What `stackvet.toml` says the app holds and calls, by name, as the report keeps it (backlog 0999, ADR-083): so a later
//! report can be set against this one and say which kind of data or outside service is new. It decides nothing.

use serde::Serialize;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Declared {
    /// `[data] categories`, as written. `None` when nobody answered, which is not "nothing".
    pub data_categories: Option<Vec<String>>,
    /// `external-apis`, by host name alone. `None` when nobody answered.
    pub outside_services: Option<Vec<String>>,
    /// Entries of `external-apis` that are not an outside host name. Counted and never repeated: one could be a whole
    /// address with a key in it.
    pub outside_services_not_named: usize,
}
