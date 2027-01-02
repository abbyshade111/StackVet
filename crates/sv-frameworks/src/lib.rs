//! Reading the OWASP frameworks and deciding what applies.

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

// Read so that `cargo` builds this crate, and every one that rests on it, again for another checkout sharing its target
// folder (`.cargo/config.toml`, backlog 1004). Nothing uses the value, and a build without it is as good.
const _: Option<&str> = option_env!("SV_CHECKOUT");

pub mod applicability;
pub mod condition;
pub mod damage;
pub mod data;
pub mod deep_stack;
pub mod fence;
pub mod home;
pub mod hostile;
pub mod load;
pub mod names;
pub mod paths;
pub mod plain;
pub mod scratch;
pub mod served;
pub mod shown;
#[doc(hidden)]
pub mod test_home;
#[cfg(test)]
mod test_home_hand_tests;
pub mod told;

pub use applicability::{ApplicabilityConfig, ConditionContext, VerificationClass};
pub use condition::{Condition, Source};
pub use load::{Frameworks, RequirementInfo};

#[cfg(test)]
mod lints_tests;
#[cfg(test)]
mod must_use_tests;
