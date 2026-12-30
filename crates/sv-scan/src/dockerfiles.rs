//! Which files are Dockerfiles, by name: one answer for `sv`'s checks and for ConfigVet (backlog 1041).
//!
//! `Containerfile` is the name Podman and Buildah look for first, and holds what a Dockerfile holds. Until 29 December
//! 2026 three places each had a list of their own: `cv` knew no `Containerfile` at all and did not say so, and `sv`
//! looked for unquoted keys in one named `Containerfile` and not in one named `Containerfile.prod`.

use crate::files::Entry;

/// The two words a Dockerfile is named with, in lower case.
const WORDS: [&str; 2] = ["dockerfile", "containerfile"];

/// Whether a file's name says it is a Dockerfile: `Dockerfile`, `Dockerfile.prod`, `api.Dockerfile`, and the same with
/// `Containerfile`, in any case. `Dockerfile.dockerignore` says what one leaves out, and is none.
pub fn is_dockerfile(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".dockerignore") || lower.ends_with(".containerignore") {
        return false;
    }
    WORDS.iter().any(|word| {
        lower
            .strip_prefix(word)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
            || lower
                .strip_suffix(word)
                .is_some_and(|rest| rest.ends_with('.'))
    })
}

/// Whether a file's name may be a Dockerfile's: one of those, or `Dockerfile-dev` and `Dockerfile_dev`, which builders
/// take when they are told the name. A script can be named so too (`dockerfile-lint`), so what one of these holds
/// settles it (`has_from`). With a dot after the dash it is some other file (`dockerfile_parser.py`).
pub fn may_be_dockerfile(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    is_dockerfile(name)
        || WORDS.iter().any(|word| {
            lower
                .strip_prefix(word)
                .is_some_and(|rest| rest.starts_with(['-', '_']) && !rest.contains('.'))
        })
}

/// Whether a line of the text is a `FROM` that names an image, which every Dockerfile has: `FROM node:22`, or
/// `FROM node:22 AS build`. A sentence that begins with "From" goes on after its second word, and is none.
pub fn has_from(text: &str) -> bool {
    text.lines().any(|line| {
        let mut words = line.split_whitespace();
        if !words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case("from"))
        {
            return false;
        }
        let mut words = words.skip_while(|word| word.starts_with("--"));
        let Some(image) = words.next() else {
            return false;
        };
        // An image a template or a build argument fills in can be written with spaces: `FROM {{ base }}`.
        image.contains(['{', '<', '$', '%', '@'])
            || words
                .next()
                .is_none_or(|word| word.eq_ignore_ascii_case("as") || word.starts_with('#'))
    })
}

/// Whether the file is a Dockerfile, by its name and, where the name leaves it open, by what it holds.
pub fn is_one(name: &str, text: &str) -> bool {
    is_dockerfile(name) || (may_be_dockerfile(name) && has_from(text))
}

/// Whether the file shows that the app has a Dockerfile, for a claim an owner makes (backlog 1047). `Dockerfile` and
/// `Containerfile` alone do by name. Any other name must hold a `FROM` line too, so that notes kept in `Dockerfile.md` bear
/// nothing out; one that cannot be read counts, since the scan would rather ask too much than call a file absent.
pub fn shows_one(entry: &Entry) -> bool {
    let name = entry.file_name();
    WORDS.iter().any(|word| name.eq_ignore_ascii_case(word))
        || (may_be_dockerfile(name) && entry.read_text().map_or(true, |text| has_from(&text)))
}

#[cfg(test)]
#[path = "dockerfiles_tests.rs"]
mod dockerfiles_tests;
