//! The kinds of deployment file `cv` knows by sight and has no reader for (backlog 1036), so that a folder deployed with
//! one is not told that no deployment file was found. Such a file is named with what was not assessed. It is not a file
//! `cv` failed to read, and on its own does not make `cv check` fail unless that is asked for.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NoReader {
    pub file: String,
    /// What the file is, as a person reads it.
    pub kind: &'static str,
}

/// Cloudflare's `wrangler`, by the three names it looks for.
fn is_wrangler(file_name: &str) -> bool {
    matches!(
        file_name,
        "wrangler.toml" | "wrangler.json" | "wrangler.jsonc"
    )
}

/// What the file is, if it is one of these.
pub fn kind(relative: &str) -> Option<&'static str> {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    is_wrangler(name).then_some("Cloudflare wrangler configuration")
}
