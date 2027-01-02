//! The checks that produce findings: what is wrong with this app, and what it is evidence about.
//!
//! `sv-scan` answers questions about what the app *is*. This answers what is *wrong with it*. The two are
//! kept apart because they fail differently: a scanner that cannot tell whether an app uses XML makes a
//! requirement not-assessed, while a check that cannot run makes a finding absent — and an absent finding
//! looks exactly like a clean result unless something says otherwise. `Coverage` is that something.

// No `unwrap()`, `dbg!`, `todo!`, or `unimplemented!` outside tests: what can fail says why with `expect`, or is
// handled (the review of 23 December 2026; `lints_tests.rs` in `sv-frameworks` holds that every crate says this).
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::dbg_macro,
        // A library prints nothing: what it has to say goes back to the program, which says it (backlog 1101).
        clippy::print_stderr,
        clippy::print_stdout,
        clippy::todo,
        clippy::unimplemented
    )
)]
// No `unsafe` in this crate, and none can be added without taking this line out (backlog 0925).
#![forbid(unsafe_code)]

/// How a pip requirements file is read, line by line, shared with `sv-run`'s install step, which reads
/// `sv-scan` only through this crate (backlog 0291).
pub use sv_scan::requirements;
pub mod adapters;
pub mod advisories;
pub mod ai;
pub mod ai_actions;
pub mod ai_bom;
pub mod ai_tool;
pub mod as_metadata;
pub mod as_settings;
pub mod ast;
mod bounded;
pub mod browser;
pub mod browser_storage;
pub mod bundled;
pub mod capabilities_word;
pub mod cert_checks;
pub mod ci_codeql;
pub mod client_tech;
pub mod coding_rules;
pub mod config;
pub mod confirm;
pub mod crypto_bom;
pub mod crypto_inventory;
pub mod cvss;
pub mod cvss4;
mod cvss4_tables;
pub mod decisions;
pub mod design;
pub mod email_sign_in;
pub mod encoding;
pub mod fetch;
pub mod finding;
pub mod git;
pub mod grants;
pub mod hand;
pub mod hosted_rules;
pub mod human;
pub mod junit;
pub mod key_in_history;
pub mod key_not_committed;
pub mod lapses;
pub mod last_resort;
pub mod launch;
pub mod level_hints;
pub mod list_file;
pub mod live_tls;
pub mod locate;
pub mod logged_ids;
pub mod logs;
pub mod look_alike;
pub mod look_away;
pub mod manifest_lock;
pub mod mcp_server;
mod missed;
pub mod staged;
// Declared here by its own name, so the test that looks for reads from the build folder knows it is a test.
#[cfg(test)]
mod missed_census_tests;
pub mod model_files;
pub mod notes;
pub mod oidc;
pub mod owner_seals;
pub mod personal_fields;
pub mod policy_word;
pub mod probes;
pub mod production;
pub mod prompts;
pub mod public_key_files;
pub mod public_keys;
pub mod public_word;
pub mod report_seal;
pub mod review;
pub mod rich_text;
pub mod route_guards;
mod rule;
pub mod run_shows;
pub mod running;
pub mod sbom;
pub mod script;
pub mod seal;
pub mod secrets;
pub mod security_contact;
pub mod service_list;
pub mod session_settings;
pub mod sign_in_paths;
pub mod signed;
pub mod signed_in;
pub mod skips;
mod ssh_format;
pub mod stack_guidance;
pub mod stand_in;
pub mod suite;
pub mod template_escaping;
pub mod test_report;
pub mod text;
// Built always, not only for this crate's tests, so the tests of `sv-run` and `sv-cli` write their
// programs the same way (backlog 0501); nothing in `sv` calls it.
pub mod outbound_rules;
pub mod signaling;
#[doc(hidden)]
pub mod test_support;
pub mod tool_files;
pub mod totp;
pub mod turn_relay;
pub mod unasked_routes;
pub mod verified;
pub mod weak_key_exchange;
pub mod weak_keys;
pub mod weaken;
pub mod workflows;
pub(crate) use sv_yaml as yaml;

pub use finding::{Confidence, Finding, Location, Reported, Secret, Severity};
pub use sbom::{Sbom, build as build_sbom};
pub use secrets::{SecretRules, SecretScan, scan_text};
pub use verified::{Tier, Verified};
