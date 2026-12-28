//! Which pages the app's owner confirmed as meant for everybody (ADR-176). The AI coding tool writes the list, and may have
//! left the sign-in check off one of them, so a page nobody confirmed counts for nothing.

use crate::seal::{Checker, as_strs, public_review_fields};

/// The pages `[stack.run.users] public` lists, less any it also calls private or an admin's.
pub fn listed(manifest: &sv_manifest::Manifest) -> Vec<String> {
    let Some(users) = &manifest.stack.run.users else {
        return Vec::new();
    };
    let kept_from_strangers =
        |page: &String| users.private.contains(page) || users.admin.contains(page);
    users
        .public
        .iter()
        .filter(|page| !kept_from_strangers(page))
        .cloned()
        .collect()
}

/// Those the owner confirmed through `sv review`, empty when none is: the seal must hold on this computer or one it
/// trusts, and the page must have been on the list it was given for.
pub fn confirmed(manifest: &sv_manifest::Manifest, seals: &Checker) -> Vec<String> {
    let Some(entry) = &manifest.public_review else {
        return Vec::new();
    };
    if seals
        .recorded(
            entry.seal.as_deref(),
            &as_strs(&public_review_fields(entry)),
        )
        .is_err()
    {
        return Vec::new();
    }
    let mut pages = listed(manifest);
    pages.retain(|page| entry.pages.contains(page));
    pages
}

#[cfg(test)]
#[path = "public_word_tests.rs"]
mod tests;
