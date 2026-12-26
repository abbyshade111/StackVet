//! V5.2.5: an archive holding a symbolic link, sent to the upload (ADR-161). Level 3 only, so asked only when
//! stackvet.toml holds the app to level 3.
//!
//! For each format the owner says the app unpacks (`unpacks-archives`, ADR-046) that can hold a link, zip and tar, an
//! ordinary archive goes first, as V5.2.3's does, to show the upload takes that format at all; then one holding the
//! same ordinary file and a link beside it, whose target is that file's own name, so a link that is followed reaches
//! nothing outside the archive. Taken is a finding; refused, with an ordinary file accepted straight after it, is
//! credited in part. A gzip holds one file and no link, and a 7z holding a link is not written here.

use super::archives::{LINK, LINKED, ordinary, with_link};
use super::*;
use sv_manifest::UploadSection;

const REQUIREMENT: &str = "V5.2.5";

/// The file name an archive of `format` is sent under.
fn file_name(format: &str, what: &str) -> String {
    match format {
        "tar" => format!("sv-probe-{what}.tar"),
        _ => format!("sv-probe-{what}.zip"),
    }
}

pub(super) fn archive_link_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    upload: &UploadSection,
    accounts: &Accounts,
    confirm: Option<&str>,
    out: &mut Outcome,
) {
    let Some(formats) = &upload.unpacks_archives else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "Whether the app refuses a compressed file holding a link: if it unpacks any, list them as \
             `unpacks-archives = [\"zip\", \"tar\"]` on the `upload` entry in stackvet.toml, and one holding a link \
             will be sent. If it unpacks none, `unpacks-archives = []` says so."
                .to_owned(),
        ));
        return;
    };
    let mut names: Vec<&'static str> = formats.iter().map(|f| f.name()).collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        out.steps.push(
            "sent no compressed file holding a link: stackvet.toml says the app unpacks none"
                .to_owned(),
        );
        return;
    }
    let (linkable, not): (Vec<&str>, Vec<&str>) =
        names.into_iter().partition(|f| with_link(f).is_some());
    for f in &not {
        out.steps.push(format!(
            "sent no {f} holding a link: {}",
            if *f == "gzip" {
                "a gzip holds one file, and no link"
            } else {
                "one holding a link is not written here"
            }
        ));
    }
    if linkable.is_empty() {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "stackvet.toml says the app unpacks only {}, and `sv` sends a link only in a zip or a tar, so \
                 whether the app refuses a compressed file holding a link was not asked.",
                not.join(" and ")
            ),
        ));
        return;
    }
    let Some(signed_in) =
        confirm.and_then(|_| sign_in(http, users, "a-archive-links", &accounts.a, &mut out.steps))
    else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "Compressed files holding a link were to be sent with a sign-in of their own, and the sign-in did not \
             work, so none was sent."
                .to_owned(),
        ));
        return;
    };
    let session = &signed_in.session;
    let token = Token {
        page: users.private.first().map(String::as_str),
        session,
        wanted: upload.form.values().any(|v| v.contains("{csrf}")),
    };
    for f in linkable {
        let Some(linked) = with_link(f) else {
            continue;
        };
        let name = file_name(f, "link-ordinary");
        let id = format!("upload-link-{f}-ordinary");
        let first = send_bytes(http, upload, (&id, &name, &ordinary(f)), session, &token);
        let Some(ordinary_answer) = first.clone().filter(|_| !refused(&first)) else {
            out.not_assessed.push((
                REQUIREMENT.to_owned(),
                format!(
                    "An ordinary small {f} was not accepted at {} ({}), so nothing here can tell a {f} refused for \
                     holding a link from one refused for being a {f} at all.",
                    upload.path,
                    status(&first)
                ),
            ));
            continue;
        };
        if super::uploads::shows_upload_form(&ordinary_answer) {
            out.not_assessed.push((
                REQUIREMENT.to_owned(),
                format!(
                    "An ordinary small {f} sent to {} was answered {} with the upload form again, and nothing \
                     showed it was kept, so nothing here can tell a {f} refused for holding a link from one refused \
                     for being a {f} at all.",
                    upload.path, ordinary_answer.status
                ),
            ));
            continue;
        }
        out.steps
            .push(format!("uploaded an ordinary small {f} to {}", upload.path));
        let what = format!("A {f} holding {LINKED} and a symbolic link, {LINK}, that points to it");
        let id = format!("upload-link-{f}");
        let name = file_name(f, "link");
        let answer = send_bytes(http, upload, (&id, &name, &linked), session, &token);
        let route = super::uploads::OnRoute {
            upload,
            ordinary_answer: &ordinary_answer,
            session,
        };
        // Accepted means answered as the ordinary archive was (backlog 0560). Not fetched back: an app may unpack an
        // archive rather than keep it as sent.
        let sent = format!(
            "sent a {f} holding a symbolic link ({} bytes as sent)",
            linked.len()
        );
        match super::uploads::took(http, &route, None, &answer, (&id, &name, None)) {
            super::uploads::Took::Unclear(why) => {
                out.steps.push(format!("{sent}: could not tell, {why}"));
                out.not_assessed.push((
                    REQUIREMENT.to_owned(),
                    format!(
                        "{what} was answered unlike the ordinary {f} at {} ({why}), so whether it was taken could \
                         not be told.",
                        upload.path
                    ),
                ));
            }
            super::uploads::Took::Yes(_) => {
                out.steps.push(format!("{sent}: accepted"));
                out.findings.push(finding_on(
                    vec![id.clone()],
                    &ARCHIVE_LINK,
                    // One for each kind of file, so each is named (backlog 0935); `on_each_upload` adds the route
                    // when there are several.
                    &crate::finding::naming(
                        "A compressed file holding a symbolic link was accepted",
                        &format!("a {f}"),
                    ),
                    Severity::Medium,
                    format!(
                        "stackvet.toml says the app unpacks {f} files. {what} was accepted at {} ({}). ASVS asks \
                         that such a file be refused, unless the app needs links, and then that a link may point \
                         only to files on a list it keeps; the link here pointed to a file inside the same archive.",
                        upload.path,
                        status(&answer)
                    ),
                ));
            }
            super::uploads::Took::No => {
                out.steps.push(format!("{sent}: refused"));
                if refusal_stands(
                    http,
                    &route,
                    &token,
                    &format!("link-{f}"),
                    REQUIREMENT,
                    &what,
                    out,
                ) {
                    out.verified.push(
                        crate::Verified::new(
                            ARCHIVE_LINK.rule_id,
                            ARCHIVE_LINK.requirement_ids,
                            format!(
                                "a {f} holding a symbolic link, refused where an ordinary {f} and an ordinary file \
                                 after it were accepted"
                            ),
                        )
                        // One archive of each format on the one upload route stackvet.toml names.
                        .in_part(),
                    );
                }
            }
        }
    }
}

#[cfg(test)]
#[path = "archive_links_tests.rs"]
mod tests;
