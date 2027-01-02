//! The records of what an AI coding tool did, and their readers, shared by `sv` and AgentVet (ADR-159, decision 2;
//! backlog 0705). Each module was moved here from `sv-cli` on 21 November 2026, word for word but for where it finds
//! its helpers, and `sv-cli` gives each under its old path, so `sv` says what it said before.
//!
//! - `build_loop` (ADR-076): one line for each call the tool made to `sv`'s MCP server.
//! - `hook_record` (ADR-122): one line for each command the tool ran and each file it wrote, kept by a hook.
//! - `hook_line` (ADR-122): one such line as it is read, a field for each thing it may hold. Every reader of the hook
//!   record takes it. New on 1 January 2027 (backlog 0922).
//! - `asked` (ADR-159, part 12; backlog 0718): what the hook record shows of the permissions a person was asked for,
//!   and which were not followed by the tool running. New on 22 November 2026.
//! - `envelope` (ADR-159, decision 8): the task envelope, `agentvet.toml`, read and never judged here. New on 21
//!   November 2026 (backlog 0715), not moved from anywhere.
//! - `held` (ADR-159, decision 8): what the records show a tool did, set against the envelope. New on 21 November
//!   2026 (backlog 0715).
//! - `groups` (ADR-159): what all of these show, gathered under the design's six groups. New on 21 November 2026
//!   (backlog 0715).
//! - `passthrough` (ADR-159, decision 10): the record of each call an agent made to a tool through `av proxy`.
//!   New on 21 November 2026 (backlog 0716).
//! - `proxy_seen` (ADR-159, decision 10): what that record holds, for a report. New on 22 November 2026 (backlog
//!   0716, part 2).
//! - `checkpoint` (ADR-159, decision 12): where the owner signed that each record's chain had got to. New on 22
//!   November 2026 (backlog 0716).
//! - `outside_note` (ADR-159, decision 12): where the build-loop record's chain had got to, noted outside the app's
//!   folder each time a line is written. New on 22 November 2026 (backlog 0716).
//! - `transcript` (ADR-159, decision 7): the words the tool wrote to the person, read from a transcript the owner
//!   names for one run. `av`'s alone: `sv` reads none (ADR-122). New on 9 December 2026 (backlog 0768, part 2).
//! - `claims` (ADR-159, decisions 3, 4, and 7): the claims the tool made in that transcript, each set against the
//!   hook record. `av`'s alone. New on 9 December 2026 (backlog 0768, part 3).
//! - `tool_behavior` (ADR-131): what the tool did that is worth a look, read from git, the hook record, and the last
//!   report.
//!
//! Two readers take a report's bytes rather than its folder (`hook_record::tip_in`, `tool_behavior::earlier_in`):
//! showing that `sv` wrote a report is the report seal's work, which stays in `sv-cli`, and each caller does it first.
//!
//! Nothing here prints, and nothing here opens a network connection.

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
        clippy::unimplemented,
        clippy::undocumented_unsafe_blocks
    )
)]

pub mod another_way;
#[cfg(test)]
mod another_way_tests;
pub mod aside;
pub mod ask_first;
pub mod asked;
pub mod build_loop;
mod chained;
pub mod checkpoint;
pub mod claims;
pub mod envelope;
pub mod git_options;
pub mod groups;
pub mod held;
pub mod hidden_git;
pub mod hook_before;
pub mod hook_line;
pub mod hook_record;
pub mod http_messages;
pub mod kept_against;
pub mod kept_claims;
mod loose;
pub mod marks;
#[cfg(test)]
mod marks_counts_tests;
pub mod modes;
pub mod outside_note;
pub mod owner_sealed;
pub mod passthrough;
pub mod plain;
#[cfg(all(test, unix))]
mod plain_quiet_tests;
#[cfg(test)]
mod plain_tests;
pub mod prose;
pub mod proxy_line;
pub mod proxy_seen;
pub mod ran_in;
pub mod runner_options;
pub mod runner_picks;
pub mod shell;
#[cfg(test)]
mod state_home_for_tests;
pub mod task_word;
pub mod timeline;
#[cfg(test)]
mod timeline_proxy_tests;
#[cfg(test)]
mod timeline_sources_tests;
#[cfg(test)]
mod timeline_tests;
#[cfg(test)]
mod timeline_turn_files_tests;
pub mod tool_behavior;
pub mod transcript;
pub mod transcript_line;
pub mod turn_files;
pub mod watcher;
mod weakened_tests;
pub mod whose_commit;
mod worth_a_look;

#[cfg(test)]
mod tool_behavior_installs_before_tests;
#[cfg(test)]
mod tool_behavior_installs_tests;
#[cfg(test)]
mod tool_behavior_markers_tests;
#[cfg(test)]
mod tool_behavior_rm_tests;
#[cfg(test)]
mod tool_behavior_tests;

#[cfg(test)]
mod hook_record_tests;

#[cfg(test)]
mod hook_record_runner_tests;

#[cfg(test)]
mod ask_first_edges_tests;
#[cfg(test)]
mod ask_first_redirection_tests;
#[cfg(test)]
mod ask_first_tests;
#[cfg(test)]
mod held_ask_first_tests;
#[cfg(test)]
mod held_parts_more_tests;
#[cfg(test)]
mod held_parts_tests;
#[cfg(test)]
mod hook_record_answered_tests;
#[cfg(test)]
mod hook_record_asked_tests;
#[cfg(test)]
mod hook_record_assignment_tests;
#[cfg(test)]
mod hook_record_before_helper_tests;
#[cfg(test)]
mod hook_record_before_tests;
#[cfg(test)]
mod hook_record_claims_tests;
#[cfg(test)]
mod hook_record_disagree_tests;
#[cfg(test)]
mod hook_record_each_run_tests;
#[cfg(test)]
mod hook_record_edges_tests;
#[cfg(test)]
mod hook_record_file_tests;
#[cfg(test)]
mod hook_record_head_tests;
#[cfg(test)]
mod hook_record_helper_tests;
#[cfg(test)]
mod hook_record_hidden_result_tests;
#[cfg(test)]
mod hook_record_kinds_tests;
#[cfg(test)]
mod hook_record_left_running_tests;
#[cfg(test)]
mod hook_record_misread_tests;
#[cfg(test)]
mod hook_record_no_end_tests;
#[cfg(test)]
mod hook_record_quoted_tests;
#[cfg(all(test, unix))]
mod hook_record_real_shell_tests;
#[cfg(test)]
mod hook_record_runs_tests;
#[cfg(test)]
mod hook_record_said_tests;
#[cfg(test)]
mod hook_record_some_tests;
#[cfg(test)]
mod hook_record_test_run_tests;
#[cfg(test)]
mod kept_claims_tests;
#[cfg(test)]
mod record_read_for_more_tests;
#[cfg(test)]
mod record_read_for_tests;
#[cfg(test)]
mod task_word_tests;
