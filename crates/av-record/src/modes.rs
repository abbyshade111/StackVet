//! The permission mode the commands and file writes on record ran in, in a report's words (backlog 0908; ADR-122
//! and ADR-159, Later, 25 December 2026).
//!
//! A report that shows no asking could not say why: nothing needed asking, or asking was off. Claude Code tells
//! every hook the mode the session is in, and the hook keeps its name (`hook_line::HookLine::mode`). This says how many
//! of the calls that ran were in each, beside the askings.
//!
//! **What is said of a mode, and what is not.** Two are explained, because what they mean for asking is plain in
//! Claude Code's own account of them: `bypassPermissions` skips the asking, and `acceptEdits` accepts file edits
//! without asking. The others are named and not explained: what `auto`, `dontAsk`, and `plan` ask about is Claude
//! Code's to say, and has changed between its versions.
//!
//! The mode is what the tool's own program told the hook. It is the tool's word, as the rest of the record is: a
//! tool that rewrote the record could write another.

use crate::asked::Seen;
use crate::hook_record::{MODES, OTHER_MODE};

fn calls(n: usize) -> String {
    match n {
        1 => "1 command or file write".to_owned(),
        n => format!("{n} commands and file writes"),
    }
}

/// The report's lines on the modes, or none when the record shows nothing as run.
pub fn lines(seen: &Seen) -> Vec<String> {
    let with_mode: usize = seen.runs_by_mode.values().sum();
    let total = with_mode + seen.runs_with_no_mode;
    if total == 0 {
        return Vec::new();
    }
    if with_mode == 0 {
        return vec![format!(
            "Permission mode: not written down for the {} on record. Those lines were kept by a copy of `sv` \
             from before it kept the mode, so this report cannot say whether asking was on.",
            calls(total)
        )];
    }
    // In Claude Code's own order, then a mode with no name here.
    let count = |mode: &str| seen.runs_by_mode.get(mode).copied().unwrap_or(0);
    let mut parts: Vec<String> = MODES
        .iter()
        .chain(std::iter::once(&OTHER_MODE))
        .filter(|mode| count(mode) > 0)
        .map(|mode| format!("{} in `{mode}`", count(mode)))
        .collect();
    if seen.runs_with_no_mode > 0 {
        parts.push(format!(
            "{} with no mode written down (kept before `sv` kept it)",
            seen.runs_with_no_mode
        ));
    }
    let mut out = vec![format!(
        "Permission mode, as Claude Code told the hook: of the {} on record, {} ran.",
        calls(total),
        joined(&parts)
    )];
    if count("bypassPermissions") > 0 {
        out.push(
            "In `bypassPermissions`, Claude Code does not ask before a call, so no asking is expected for those: \
             that none is on record for them says nothing about what you would have allowed."
                .to_owned(),
        );
    }
    if count("acceptEdits") > 0 {
        out.push(
            "In `acceptEdits`, file edits are accepted without asking; a command can still be asked about."
                .to_owned(),
        );
    }
    if count(OTHER_MODE) > 0 {
        out.push(format!(
            "`{OTHER_MODE}` is a mode this copy of `av` has no name for, so its name was not kept."
        ));
    }
    out
}

/// "a", "a and b", "a, b, and c".
fn joined(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [most @ .., last] => format!("{}, and {last}", most.join(", ")),
    }
}

#[cfg(test)]
#[path = "modes_tests.rs"]
mod tests;
