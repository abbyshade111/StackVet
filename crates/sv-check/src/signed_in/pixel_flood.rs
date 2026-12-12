//! V5.2.6: an image huge in pixels, sent to the upload (ADR-161). Level 3 only, so asked only when stackvet.toml holds
//! the app to level 3.
//!
//! The image is the first GIF, PNG, or JPEG on `accepts` (a GIF without it). A real small one of that kind goes first, an
//! image any reader opens, so the upload is shown to take that kind of image at all; then one whose header says 30,000
//! by 30,000 pixels and which holds about a kilobyte (`images`). Taken is a finding; refused, with an ordinary file
//! accepted straight after it, is credited in part. A crash or no answer to it is never a refusal: the crash guard
//! (`RESTS_ON_A_REFUSAL`) withdraws the credit and says so.

use super::images::{FLOOD_SIDE, flood, small};
use super::uploads::kind::first_image;
use super::*;
use sv_manifest::UploadSection;

const REQUIREMENT: &str = "V5.2.6";

pub(super) fn pixel_flood_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    upload: &UploadSection,
    accounts: &Accounts,
    confirm: Option<&str>,
    out: &mut Outcome,
) {
    let Some(kind) = first_image(upload.accepts.as_deref()) else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "`accepts` under the `upload` entry for {} names no GIF, PNG, or JPEG, the images `sv` can make, so \
                 whether the app refuses an image huge in pixels was not asked. If the app takes images, add the \
                 kind to `accepts`.",
                upload.path
            ),
        ));
        return;
    };
    let (Some(control), Some(huge)) = (small(kind.ext), flood(kind.ext)) else {
        return;
    };
    if let Some(most) = upload.max_bytes
        && huge.len() as u64 > most
    {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "The image huge in pixels is {} bytes, more than the {most} stackvet.toml says {} accepts, so a \
                 refusal could not be told from one for its size, and it was not sent.",
                huge.len(),
                upload.path
            ),
        ));
        return;
    }
    let Some(signed_in) =
        confirm.and_then(|_| sign_in(http, users, "a-pixels", &accounts.a, &mut out.steps))
    else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "An image huge in pixels was to be sent with a sign-in of its own, and the sign-in did not work, so it \
             was not sent."
                .to_owned(),
        ));
        return;
    };
    let session = &signed_in.session;
    let token = super::uploads::Token {
        page: users.private.first().map(String::as_str),
        session,
        wanted: upload.form.values().any(|v| v.contains("{csrf}")),
    };
    let short = kind.short;
    let ext = kind.ext;
    let name = format!("sv-probe-pixels-ordinary.{ext}");
    let first = super::uploads::send_bytes(
        http,
        upload,
        ("upload-pixels-ordinary", &name, &control),
        session,
        &token,
    );
    let Some(ordinary_answer) = first.clone().filter(|_| !super::uploads::refused(&first)) else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "A real small {short}, one pixel each way, was not accepted at {} ({}), so nothing here can tell an \
                 image refused for its size in pixels from one refused for being a {short} at all.",
                upload.path,
                status(&first)
            ),
        ));
        return;
    };
    if super::uploads::shows_upload_form(&ordinary_answer) {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "A real small {short} sent to {} was answered {} with the upload form again, and nothing showed it \
                 was kept, so nothing here can tell an image refused for its size in pixels from one refused for \
                 being a {short} at all.",
                upload.path, ordinary_answer.status
            ),
        ));
        return;
    }
    out.steps.push(format!(
        "uploaded a real small {short}, one pixel each way, to {}",
        upload.path
    ));
    let what = format!(
        "A {short} whose header says {FLOOD_SIDE} by {FLOOD_SIDE} pixels, in {} bytes",
        huge.len()
    );
    let id = "upload-pixels";
    let name = format!("sv-probe-pixels.{ext}");
    let answer = super::uploads::send_bytes(http, upload, (id, &name, &huge), session, &token);
    let route = super::uploads::OnRoute {
        upload,
        ordinary_answer: &ordinary_answer,
        session,
    };
    let sent = format!("sent a {short} whose header says {FLOOD_SIDE} by {FLOOD_SIDE} pixels");
    // Accepted means answered as the small image was. Not fetched back: an app may keep a smaller copy, or none.
    match super::uploads::took(http, &route, None, &answer, (id, &name, None)) {
        super::uploads::Took::Unclear(why) => {
            out.steps.push(format!("{sent}: could not tell, {why}"));
            out.not_assessed.push((
                REQUIREMENT.to_owned(),
                format!(
                    "{what} was answered unlike the small {short} at {} ({why}), so whether it was taken could not \
                     be told.",
                    upload.path
                ),
            ));
        }
        super::uploads::Took::Yes(_) => {
            out.steps.push(format!("{sent}: accepted"));
            out.findings.push(finding_on(
                vec![id.to_owned()],
                &IMAGE_PIXEL_FLOOD,
                "An image huge in pixels was accepted",
                Severity::Medium,
                format!(
                    "{what}, was accepted at {} ({}), where a real small {short} was accepted just before. ASVS asks \
                     that an image larger in pixels than the most the app allows be refused.",
                    upload.path,
                    status(&answer)
                ),
            ));
        }
        super::uploads::Took::No => {
            out.steps.push(format!("{sent}: refused"));
            if super::uploads::refusal_stands(
                http,
                &route,
                &token,
                "pixels",
                REQUIREMENT,
                &what,
                out,
            ) {
                out.verified.push(
                    crate::Verified::new(
                        IMAGE_PIXEL_FLOOD.rule_id,
                        IMAGE_PIXEL_FLOOD.requirement_ids,
                        format!(
                            "a {short} whose header says {FLOOD_SIDE} by {FLOOD_SIDE} pixels, refused where a real \
                             small {short} and an ordinary file after it were accepted"
                        ),
                    )
                    // One image, of one kind and one size, on the one upload route stackvet.toml names.
                    .in_part(),
                );
            }
        }
    }
}

#[cfg(test)]
#[path = "pixel_flood_tests.rs"]
mod tests;
