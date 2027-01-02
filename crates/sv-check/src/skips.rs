//! What a check could not ask, and why, in the words the report uses.
//!
//! Something not asked is never a pass and never a failure, so a check that could not run says so here. `skip` is the
//! one way to add a line (backlog 0871): nothing else can reach the list, so no line is added without what it is about
//! and a reason.

/// How a line about a check itself begins, where the check names no requirement.
pub const A_CHECK: &str = "the check ";

/// Each thing not assessed: what it is about (requirement ids, or a check's own name), and the reason.
///
/// ```compile_fail,E0599
/// let mut skips = sv_check::skips::Skips::default();
/// skips.push(("V6.2.1".to_owned(), String::new()));
/// ```
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Skips(Vec<(String, String)>);

impl Skips {
    /// The one line: `what` was not assessed, because `why`.
    #[track_caller]
    pub fn of(what: impl Into<String>, why: impl Into<String>) -> Skips {
        let mut one = Skips::default();
        one.skip(what, why);
        one
    }

    /// What a credit or a finding taken back was about: the requirements it named, or the check itself when it named
    /// none (`probe.email-change-role-trusted`). Without it, the report's line began with nothing before its comma.
    pub(crate) fn about(requirement_ids: &[String], check: &str) -> String {
        if requirement_ids.is_empty() {
            format!("{A_CHECK}`{check}`")
        } else {
            requirement_ids.join(", ")
        }
    }

    /// `what` was not assessed, because `why`.
    #[track_caller]
    pub fn skip(&mut self, what: impl Into<String>, why: impl Into<String>) {
        let (what, why) = (what.into(), why.into());
        debug_assert!(
            !what.trim().is_empty() && !why.trim().is_empty(),
            "something not assessed says what and why: {what:?}, {why:?}"
        );
        self.0.push((what, why));
    }

    /// The lines of another check, after these.
    pub fn extend(&mut self, more: impl IntoIterator<Item = (String, String)>) {
        for (what, why) in more {
            self.skip(what, why);
        }
    }

    /// Keeps the lines `wanted` says to keep: what one way of asking could not see, another may have.
    pub fn retain(&mut self, mut wanted: impl FnMut(&str) -> bool) {
        self.0.retain(|(what, _)| wanted(what));
    }

    /// Each reason, to be cleaned of what must not be shown (`crate::script`'s `keep_out`).
    pub fn reasons_mut(&mut self) -> impl Iterator<Item = &mut String> {
        self.0.iter_mut().map(|(_, why)| why)
    }

    pub fn as_slice(&self) -> &[(String, String)] {
        &self.0
    }
}

impl std::ops::Deref for Skips {
    type Target = [(String, String)];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl IntoIterator for Skips {
    type Item = (String, String);
    type IntoIter = std::vec::IntoIter<(String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl<'a> IntoIterator for &'a Skips {
    type Item = &'a (String, String);
    type IntoIter = std::slice::Iter<'a, (String, String)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[cfg(test)]
#[path = "skips_tests.rs"]
mod tests;
