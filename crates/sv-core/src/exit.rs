//! The numbers `sv`, `cv`, and `av` end with, and what `--fail-on` asks for, in one place (ADR-029, Later, 30 December
//! 2026; backlog 0872), so a pipeline that runs more than one of them reads each the same way. When each is given is
//! ADR-029's to say, and `sv-cli`'s `exit` says it for `sv`.

use crate::Severity;
use std::fmt;

/// The run finished, and nothing it was asked to fail on happened.
pub const CLEAN: u8 = 0;
/// Something needs a person: a finding `--fail-on attention` asked about, or a report whose seal does not hold.
pub const ATTENTION: u8 = 1;
/// Part of what was asked could not be checked.
pub const NOT_ASSESSED: u8 = 2;
/// The program itself failed, or was asked for something it cannot do, so there is no result.
pub const FAILED: u8 = 3;

/// What `--fail-on` asked for. The default, nothing, still ends with 2 when a check could not run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct FailOn {
    /// End with 1 for a finding at this severity or worse.
    pub attention: Option<Severity>,
    /// End with 2 also for the narrower gaps each program lists.
    pub not_assessed: bool,
}

/// A `--fail-on` that asks for something there is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAChoice(String);

impl std::error::Error for NotAChoice {}

impl fmt::Display for NotAChoice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FailOn {
    /// `attention`, `attention:SEVERITY`, `not-assessed`, or `any`, several separated by commas.
    pub fn parse(value: &str) -> Result<FailOn, NotAChoice> {
        let mut fail_on = FailOn::default();
        for word in value.split(',').map(str::trim) {
            fail_on = fail_on.and(FailOn::one(word)?);
        }
        Ok(fail_on)
    }

    fn one(word: &str) -> Result<FailOn, NotAChoice> {
        let attention = |severity| FailOn {
            attention: Some(severity),
            not_assessed: false,
        };
        Ok(match word.split_once(':') {
            None if word == "attention" => attention(Severity::Low),
            None if word == "not-assessed" => FailOn {
                attention: None,
                not_assessed: true,
            },
            None if word == "any" => FailOn {
                attention: Some(Severity::Low),
                not_assessed: true,
            },
            Some(("attention", severity)) => attention(match severity {
                "critical" => Severity::Critical,
                "high" => Severity::High,
                "medium" => Severity::Medium,
                "low" => Severity::Low,
                "info" => Severity::Info,
                other => {
                    return Err(NotAChoice(format!(
                        "--fail-on attention:{other}: the severity is one of critical, high, medium, low, or info"
                    )));
                }
            }),
            _ => {
                return Err(NotAChoice(format!(
                    "--fail-on {word}: it takes attention, attention:SEVERITY, not-assessed, or any, several separated \
                     by commas"
                )));
            }
        })
    }

    /// Both together: whatever either would fail on.
    #[must_use]
    pub fn and(self, more: FailOn) -> FailOn {
        FailOn {
            attention: match (self.attention, more.attention) {
                // Severity orders worst first, so the lower bar of two is the larger.
                (Some(a), Some(b)) => Some(a.max(b)),
                (a, b) => a.or(b),
            },
            not_assessed: self.not_assessed || more.not_assessed,
        }
    }

    /// Every `--fail-on WHAT` taken out of `args`, added up, with the arguments left over.
    pub fn take(args: &[String]) -> Result<(FailOn, Vec<String>), NotAChoice> {
        let mut fail_on = FailOn::default();
        let mut rest = Vec::new();
        let mut words = args.iter();
        while let Some(arg) = words.next() {
            if arg == "--fail-on" {
                let Some(value) = words.next() else {
                    return Err(NotAChoice(
                        "--fail-on needs a value: attention[:SEVERITY], not-assessed, or any"
                            .to_owned(),
                    ));
                };
                fail_on = fail_on.and(FailOn::parse(value)?);
            } else {
                rest.push(arg.clone());
            }
        }
        Ok((fail_on, rest))
    }

    /// Whether any of `severities` is at or above the bar that was asked for.
    pub fn attention_for(&self, severities: impl IntoIterator<Item = Severity>) -> bool {
        self.attention
            .is_some_and(|bar| severities.into_iter().any(|s| s <= bar))
    }
}

#[cfg(test)]
#[path = "exit_tests.rs"]
mod exit_tests;
