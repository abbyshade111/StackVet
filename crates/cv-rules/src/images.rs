//! Whether each image a Dockerfile or a compose service starts from is named by its digest (backlog 0820). A tag is a
//! name whoever publishes the image can move, and Docker says so on its own page ("Image tags are mutable, meaning a
//! publisher can update a tag to point to a new image", read on 31 December 2026). A digest is a sum of what the image
//! holds, so the same one is always the same image.
//!
//! Read: every `FROM`, every `COPY --from=` and `RUN --mount=…,from=` that names an image, and a compose service's
//! `image`, when the service is not built here. Not read: the `# syntax=` line, which names the program that reads the
//! Dockerfile, and an image in a Kubernetes manifest, an ECS task, or anything else.

use crate::dockerfile::Stage;
use crate::outcome::{Assessed, Outcome, Place, Rule};
use crate::unit::{Image, Layer, filled_in};
use crate::{Folder, rules};

/// How an image is named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    ByDigest,
    /// By a tag, or by nothing but its name, which Docker takes as the tag `latest`.
    ByTag,
    /// A variable, or something after an `@` that is no digest.
    Unclear,
}

pub fn named(image: &str) -> Named {
    if let Some((_, digest)) = image.rsplit_once('@') {
        // Whatever fills in the name before it, the digest decides what is fetched.
        let hex = |text: &str, long: usize| {
            text.len() == long && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        };
        let whole = digest.strip_prefix("sha256:").is_some_and(|d| hex(d, 64))
            || digest.strip_prefix("sha512:").is_some_and(|d| hex(d, 128));
        return if whole {
            Named::ByDigest
        } else {
            Named::Unclear
        };
    }
    // `sha256:…` alone is an image already on the computer, by its id.
    if filled_in(image) || image.starts_with("sha256:") {
        return Named::Unclear;
    }
    Named::ByTag
}

/// Each image from outside the file that its stages start from or copy from, once each, with its line.
pub fn from_outside(stages: &[Stage]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    let mut take = |name: &str, line: usize, before: &[Stage], copied: bool| {
        let name = name.trim_matches(['"', '\'']);
        let is_stage = before
            .iter()
            .any(|s| s.alias.as_deref() == Some(name.to_ascii_lowercase().as_str()))
            || (copied && name.bytes().all(|b| b.is_ascii_digit()));
        // `scratch` is Docker's word for starting from nothing.
        if !name.is_empty() && name != "scratch" && !is_stage && !out.iter().any(|(n, _)| n == name)
        {
            out.push((name.to_owned(), line));
        }
    };
    for (index, stage) in stages.iter().enumerate() {
        let earlier = stages.get(..index).unwrap_or_default();
        take(&stage.from, stage.from_line, earlier, false);
        for step in &stage.steps {
            for word in step.rest.split_whitespace() {
                match step.word.as_str() {
                    "COPY" => {
                        if let Some(from) = word.strip_prefix("--from=") {
                            take(from, step.line, earlier, true);
                        }
                    }
                    "RUN" => {
                        let from = word
                            .strip_prefix("--mount=")
                            .and_then(|m| m.split(',').find_map(|p| p.strip_prefix("from=")));
                        if let Some(from) = from {
                            take(from, step.line, earlier, true);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    out
}

/// The rule, asked of each Dockerfile, and of each compose service that is not built here.
pub fn no_digest(folder: &Folder) -> Vec<Assessed> {
    // An image a compose service here builds is fetched from nowhere, whoever else starts from it.
    let built: Vec<Image> = folder
        .units
        .iter()
        .filter(|u| u.layer == Layer::Compose && u.build.is_some())
        .filter_map(|u| u.image.as_deref().map(latest))
        .collect();
    let fetched = |images: Vec<(String, usize)>| -> Vec<(String, usize)> {
        images
            .into_iter()
            .filter(|(name, _)| !built.contains(&latest(name)))
            .collect()
    };
    let rule = &rules::IMAGE_NO_DIGEST;
    let mut out = Vec::new();
    for d in &folder.dockerfiles {
        let line = d.stages.last().map_or(1, |s| s.from_line);
        let images = fetched(from_outside(&d.stages));
        out.extend(assessed(
            rule,
            format!("the image built from {}", d.file),
            (&d.file, line, Layer::Dockerfile),
            &images,
        ));
    }
    for u in &folder.units {
        if u.layer != Layer::Compose || u.build.is_some() {
            continue;
        }
        let Some(image) = &u.image else { continue };
        let line = u.image_line.unwrap_or(u.line);
        out.extend(assessed(
            rule,
            u.describe(),
            (&u.file, u.line, Layer::Compose),
            &fetched(vec![(image.clone(), line)]),
        ));
    }
    out
}

/// An image's name with the tag Docker takes when none is written.
fn latest(name: &str) -> Image {
    let mut image = Image::parse(name);
    image.tag.get_or_insert_with(|| "latest".to_owned());
    image
}

/// One line for what a unit fetches: a finding that names each image with no digest, or not assessed where one cannot be
/// read, or a credit when every one has a digest. Nothing for a unit that fetches none.
fn assessed(
    rule: &Rule,
    unit: String,
    (file, line, layer): (&str, usize, Layer),
    images: &[(String, usize)],
) -> Option<Assessed> {
    let place = |line: usize| Place {
        file: file.to_owned(),
        line,
        layer,
    };
    let of = |how: Named| -> Vec<&(String, usize)> {
        images
            .iter()
            .filter(|(name, _)| named(name) == how)
            .collect()
    };
    let said = |some: &[&(String, usize)]| {
        some.iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (tagged, unclear, pinned) = (of(Named::ByTag), of(Named::Unclear), of(Named::ByDigest));
    let outcome = if let Some((_, first)) = tagged.first() {
        Outcome::SetUnsafe {
            value: said(&tagged),
            at: place(*first),
        }
    } else if let Some((name, first)) = unclear.first() {
        Outcome::Unknown {
            why: format!(
                "`{name}` ({file} line {first}) is filled in by a variable, or is not a name with a digest cv can read, so \
                 which image it is cannot be told from the file"
            ),
        }
    } else {
        Outcome::SetSafe {
            value: said(&pinned),
            at: place(pinned.first()?.1),
        }
    };
    Some(Assessed {
        rule_id: rule.id,
        setting: rule.setting,
        unit,
        unit_at: place(line),
        outcome,
        reported_by: None,
    })
}

#[cfg(test)]
#[path = "images_tests.rs"]
mod images_tests;
