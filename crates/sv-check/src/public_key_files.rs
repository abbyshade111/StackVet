//! The public keys written in the app's own files, for the check of its sign-in token (ADR-178, backlog 0894): a file of
//! its own (`keys/public.pem`), or a value in the code or a settings file. A public key is no secret, and is never shown.

use sv_scan::files::Listing;

const OPENINGS: [&str; 2] = [
    "-----BEGIN PUBLIC KEY-----",
    "-----BEGIN RSA PUBLIC KEY-----",
];

/// Each public key in the app's files, once, in the order the files are listed.
pub fn keys(listing: &Listing) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for entry in listing.app_files() {
        // A file that is not text, or too large to be one that holds a key, holds none this could use.
        let Ok(text) = entry.read_text() else {
            continue;
        };
        for key in keys_in(&text) {
            if !all.contains(&key) {
                all.push(key);
            }
        }
    }
    all
}

/// Each public key in `text`, from its first dash to its last, its lines ended as a program would hold them: a settings file
/// writes a whole key on one line with `\n` where each line ends.
fn keys_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for opening in OPENINGS {
        for (at, _) in text.match_indices(opening) {
            let closing = opening.replace("BEGIN", "END");
            let Some(end) = text[at..].find(&closing) else {
                continue;
            };
            let key = &text[at..at + end + closing.len()];
            let body = &key[opening.len()..key.len() - closing.len()];
            // Only a key: a page that explains one leaves its middle out, and code that puts one together has quotes in it.
            let is_key = body.len() > 40
                && body
                    .replace("\\n", "\n")
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+/=\r\n".contains(c));
            if is_key {
                found.push(key.replace("\\n", "\n"));
            }
        }
    }
    found
}

#[cfg(test)]
#[path = "public_key_files_tests.rs"]
mod tests;
