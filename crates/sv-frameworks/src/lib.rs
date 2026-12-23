//! Reading the OWASP frameworks and deciding what applies.

pub mod applicability;
pub mod condition;
pub mod data;
pub mod deep_stack;
pub mod home;
pub mod load;
pub mod names;
pub mod paths;
pub mod plain;
pub mod scratch;
#[doc(hidden)]
pub mod test_home;

pub use applicability::{ApplicabilityConfig, ConditionContext, VerificationClass};
pub use condition::{Condition, Source};
pub use load::{Frameworks, RequirementInfo};
