//! Every seal in a manifest, with whether it holds for the entry it is on (backlog 0839). AgentVet reads this to tell a
//! seal the owner made through `sv review` and the tool only committed from one the tool wrote: a seal holds only if it
//! was made with the owner's review key on this computer, or signed with a key the list of trusted keys names for this
//! app, over that very entry's fields. The walk covers each kind of entry `sv review` seals in `stackvet.toml`; the
//! answers in the notes files are not in it.

use crate::seal::{self, Checker};
use sv_manifest::Manifest;

/// One seal on an entry of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnEntry {
    /// The seal, as written.
    pub seal: String,
    /// Whether the entry is given as the owner's (`by = "owner"`).
    pub by_owner: bool,
    /// Whether the seal holds for the entry's fields, checked as `sv report` checks it.
    pub holds: bool,
    /// The fields the seal is over, which say which entry it is.
    pub fields: Vec<String>,
}

/// Every seal in `manifest`, each checked with `checker`; and every entry given as the owner's with no seal, as one
/// whose seal does not hold.
pub fn every(manifest: &Manifest, checker: &Checker) -> Vec<OnEntry> {
    let mut out = Vec::new();
    let owner = |by: Option<&str>| by.map(str::trim) == Some(crate::design::OWNER);
    let mut add = |seal: Option<&String>, by_owner: bool, fields: Vec<String>| {
        let seal = seal.map(|s| s.trim()).unwrap_or("");
        if seal.is_empty() && !by_owner {
            return;
        }
        let holds = !seal.is_empty()
            && checker
                .recorded(Some(seal), &seal::as_strs(&fields))
                .is_ok();
        out.push(OnEntry {
            seal: seal.to_owned(),
            by_owner,
            holds,
            fields,
        });
    };
    for e in &manifest.finding_review {
        add(
            e.seal.as_ref(),
            owner(e.by.as_deref()),
            seal::finding_review_fields(e),
        );
    }
    for e in &manifest.left_out {
        add(
            e.seal.as_ref(),
            owner(e.by.as_deref()),
            seal::left_out_fields(e),
        );
    }
    for (id, a) in &manifest.design {
        add(
            a.seal.as_ref(),
            owner(a.by.as_deref()),
            seal::design_answer_fields(id, a),
        );
        if let Some(c) = &a.confirmed {
            add(
                c.seal.as_ref(),
                owner(c.by.as_deref()),
                seal::manifest_confirmation_fields("design", id, c),
            );
        }
    }
    for (id, h) in &manifest.checked_by_hand {
        add(
            h.seal.as_ref(),
            owner(h.by.as_deref()),
            seal::hand_check_fields(id, h),
        );
        if let Some(c) = &h.confirmed {
            add(
                c.seal.as_ref(),
                owner(c.by.as_deref()),
                seal::manifest_confirmation_fields("checked-by-hand", id, c),
            );
        }
    }
    for e in &manifest.checklist_done {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::checklist_done_fields(e),
        );
    }
    if let Some(e) = &manifest.scope_review {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::scope_review_fields(e),
        );
    }
    if let Some(e) = &manifest.capabilities_review {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::capabilities_review_fields(e),
        );
    }
    if let Some(e) = &manifest.policy_review {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::policy_review_fields(e),
        );
    }
    if let Some(e) = &manifest.public_review {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::public_review_fields(e),
        );
    }
    if let Some(e) = &manifest.account_changes_review {
        add(
            e.seal.as_ref(),
            owner(Some(&e.by)),
            seal::account_changes_review_fields(e),
        );
    }
    out
}

#[cfg(test)]
#[path = "owner_seals_tests.rs"]
mod tests;
