//! V14.2.8: a photo's location and camera, and whether the app serves them back (ADR-161). Level 3 only, so asked only
//! when stackvet.toml holds the app to level 3.
//!
//! Where the route takes JPEG (`accepts`) and says where an upload is served (`serves-at`), a one-pixel JPEG photo is
//! sent carrying a made-up camera make and model and a made-up place it was taken (GPS), and fetched back from where
//! the app serves it. Any of those still in it is a finding. None of them, in a JPEG that came back whole, is credited
//! in part: one photo, of one file type, on one route.
//!
//! The answers `sv` reads are text, with every byte that is not ASCII replaced, and cut at `KEPT_CHARS`; so each value
//! the photo carries is ASCII text (`images`), and a photo that came back longer than the cut is not judged.
//!
//! The credit rests on a whole JPEG served back with a 2xx answer, which a crash or no answer never is; a refused or
//! crashed upload is not assessed. So it is not in `RESTS_ON_A_REFUSAL`, and the crash guard's photo scenario shows a
//! crash on either request credits nothing.

use super::images::{LATITUDE, LONGITUDE, MAKE, MODEL, PLACE, with_metadata};
use super::uploads::kind::takes_jpeg;
use super::*;
use sv_manifest::UploadSection;

const REQUIREMENT: &str = "V14.2.8";

/// The name the photo is sent under.
const NAME: &str = "sv-probe-metadata.jpg";

pub(super) fn image_metadata_checks(
    http: &mut dyn Http,
    users: &UsersSection,
    upload: &UploadSection,
    accounts: &Accounts,
    confirm: Option<&str>,
    out: &mut Outcome,
) {
    if !takes_jpeg(upload.accepts.as_deref()) {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Whether the app removes where a photo was taken from it: `sv` sends a JPEG photo for this, and \
                 `accepts` under the `upload` entry for {} does not name JPEG. If the app takes photos, add \
                 `\"jpg\"` to `accepts`.",
                upload.path
            ),
        ));
        return;
    }
    let Some(serves_at) = upload.serves_at.as_deref() else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "Whether the app removes where a photo was taken from it: the photo has to be fetched back to tell, \
                 and stackvet.toml does not say where {} serves an upload. Add `serves-at = \"/files/{{name}}\"` \
                 (the address, with `{{name}}` where the file's name goes) to the `upload` entry.",
                upload.path
            ),
        ));
        return;
    };
    let Some(signed_in) =
        confirm.and_then(|_| sign_in(http, users, "a-metadata", &accounts.a, &mut out.steps))
    else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            "A photo carrying a location was to be sent with a sign-in of its own, and the sign-in did not work, so \
             it was not sent."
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
    let photo = with_metadata();
    let answer = super::uploads::send_bytes(
        http,
        upload,
        ("upload-metadata", NAME, &photo),
        session,
        &token,
    );
    let Some(taken) = answer.clone().filter(|_| !super::uploads::refused(&answer)) else {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "A JPEG photo carrying a made-up location was not accepted at {} ({}), so what the app keeps of a \
                 photo's metadata could not be seen.",
                upload.path,
                status(&answer)
            ),
        ));
        return;
    };
    if super::uploads::shows_upload_form(&taken) {
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "A JPEG photo sent to {} was answered {} with the upload form again, and nothing showed it was kept, \
                 so what the app keeps of a photo's metadata could not be seen.",
                upload.path, taken.status
            ),
        ));
        return;
    }
    out.steps.push(format!(
        "uploaded a JPEG photo carrying a made-up camera and place it was taken to {}",
        upload.path
    ));
    let path = serves_at.replace("{name}", NAME);
    let fetched = http.send(&get("upload-metadata-served", &path, session));
    let Some(back) = fetched.clone().filter(|r| (200..300).contains(&r.status)) else {
        out.steps.push(format!(
            "fetched the photo back from {path}: {}",
            status(&fetched)
        ));
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "The photo was accepted, and was not found where stackvet.toml says uploads are served, {path} ({}), \
                 so what the app keeps of its metadata could not be seen. An app that renames what it keeps cannot be \
                 fetched back by the name sent.",
                status(&fetched)
            ),
        ));
        return;
    };
    // A JPEG's first three bytes are none of them ASCII, so in the text `sv` reads they are three replacements.
    let a_jpeg = back
        .header("content-type")
        .is_some_and(|t| t.trim().to_ascii_lowercase().starts_with("image/jpeg"))
        || back.body.starts_with("\u{fffd}\u{fffd}\u{fffd}");
    if !a_jpeg {
        out.steps
            .push(format!("fetched the photo back from {path}: not a JPEG"));
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "The photo was accepted, and what {path} served back was not a JPEG, so whether its metadata was \
                 removed could not be seen."
            ),
        ));
        return;
    }
    let kept: Vec<&str> = [
        (MAKE.as_bytes(), "the camera's make"),
        (MODEL.as_bytes(), "the camera's model"),
        (LATITUDE.as_slice(), "the latitude"),
        (LONGITUDE.as_slice(), "the longitude"),
        (PLACE.as_bytes(), "the place's name"),
    ]
    .into_iter()
    .filter(|(value, _)| {
        back.body
            .contains(std::str::from_utf8(value).unwrap_or_default())
    })
    .map(|(_, what)| what)
    .collect();
    if !kept.is_empty() {
        let said = join_and(&kept);
        out.steps.push(format!(
            "fetched the photo back from {path}: it still says {said}"
        ));
        out.findings.push(finding_on(
            vec!["upload-metadata".to_owned(), "upload-metadata-served".to_owned()],
            &UPLOAD_METADATA,
            "An uploaded photo's location or camera was served back",
            Severity::Medium,
            format!(
                "A JPEG photo carrying a made-up camera make and model and a made-up place it was taken was \
                 uploaded to {} and fetched back from {path}, and it still says {said}. ASVS asks that such \
                 information be removed from a file people upload, unless they agreed to it being kept.",
                upload.path
            ),
        ));
        return;
    }
    if back.body.chars().count() >= crate::probes::KEPT_CHARS {
        out.steps.push(format!(
            "fetched the photo back from {path}: longer than the part `sv` keeps"
        ));
        out.not_assessed.push((
            REQUIREMENT.to_owned(),
            format!(
                "The photo {path} served back was longer than the part of an answer `sv` keeps, so metadata past \
                 that part could not be seen."
            ),
        ));
        return;
    }
    out.steps.push(format!(
        "fetched the photo back from {path}: no camera and no place it was taken"
    ));
    out.verified.push(
        crate::Verified::new(
            UPLOAD_METADATA.rule_id,
            UPLOAD_METADATA.requirement_ids,
            format!(
                "a JPEG photo's camera and the place it was taken, gone from what {path} served back after it was \
                 uploaded"
            ),
        )
        // One photo, of one file type, on the one upload route stackvet.toml names.
        .in_part(),
    );
}

/// "a", "a and b", "a, b, and c".
fn join_and(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

#[cfg(test)]
#[path = "image_metadata_tests.rs"]
mod tests;
