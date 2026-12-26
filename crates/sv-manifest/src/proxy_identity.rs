//! An app that takes who is signed in from a header a trusted proxy sets (backlog 0823, ADR-171).
//!
//! Tailscale Serve, oauth2-proxy, Cloudflare Access, and Google's Identity-Aware Proxy each sign people in before a
//! request reaches the app, and tell the app who is asking in a header on every request. Such an app keeps no
//! passwords and no sign-in sessions of its own. Its owner says so with two lines under `[stack.auth]`:
//!
//! ```toml
//! [stack.auth]
//! via = "proxy-header"
//! header = "Tailscale-User-Login"
//! ```
//!
//! The lines are the owner's word, and are held to the rule every answer is held to: code that checks a password or
//! keeps a session makes the requirements about it apply again (`resolve`).

use crate::Manifest;
use serde::Deserialize;

/// How people are signed in, when it is not the app that does it.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum AuthVia {
    /// A proxy in front of the app signs people in and names who is asking in a header on every request.
    ProxyHeader,
}

/// Whether `name` can be the name of an HTTP header: one or more of the characters a header's name may hold
/// (RFC 9110, a token), so no space, colon, or line break a request could be bent with.
fn names_a_header(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

/// Headers every request carries for some other reason, which a proxy never uses to say who is asking: naming one
/// would have `sv` send a request that says something else than meant.
const NOT_AN_IDENTITY: &[&str] = &[
    "host",
    "cookie",
    "authorization",
    "content-type",
    "content-length",
    "user-agent",
    "origin",
    "referer",
    "accept",
    "connection",
];

impl Manifest {
    /// The header a trusted proxy names the signed-in person in, when stackvet.toml says the app takes who is
    /// signed in from one (`[stack.auth] via = "proxy-header"`). `None` for every other app.
    pub fn identity_header(&self) -> Option<&str> {
        let auth = self.stack.auth.as_ref()?;
        (auth.via == Some(AuthVia::ProxyHeader))
            .then_some(auth.header.as_deref())
            .flatten()
    }

    /// Why the two lines about a proxy's header cannot be used as written, in words that say what to write; `None`
    /// when they can, or are not there.
    pub(crate) fn identity_header_refused(&self) -> Option<String> {
        let auth = self.stack.auth.as_ref()?;
        match (auth.via, auth.header.as_deref()) {
            (None, None) => None,
            (None, Some(_)) => Some(
                "gives `header` under `[stack.auth]` without `via`: write `via = \"proxy-header\"` beside it if a \
                 proxy in front of the app signs people in and names who is asking in that header, or leave `header` \
                 out"
                    .to_owned(),
            ),
            (Some(AuthVia::ProxyHeader), None) => Some(
                "gives `via = \"proxy-header\"` under `[stack.auth]` without `header`: add the name of the header \
                 the proxy sets, such as `header = \"Tailscale-User-Login\"`"
                    .to_owned(),
            ),
            (Some(AuthVia::ProxyHeader), Some(header)) => {
                if !names_a_header(header) {
                    Some(format!(
                        "gives `header = {header:?}` under `[stack.auth]`, which cannot be the name of a header: \
                         write the name alone, such as `header = \"Tailscale-User-Login\"`"
                    ))
                } else if NOT_AN_IDENTITY.contains(&header.to_ascii_lowercase().as_str()) {
                    Some(format!(
                        "gives `header = {header:?}` under `[stack.auth]`, which every request carries for another \
                         reason: write the header the proxy sets to say who is signed in, such as `header = \
                         \"Tailscale-User-Login\"`"
                    ))
                } else if self.capabilities.auth == Some(false) {
                    Some(
                        "gives `via = \"proxy-header\"` under `[stack.auth]` and `auth = false` under \
                         `[capabilities]`: an app whose proxy signs people in has sign-in, so write `auth = true`, \
                         or leave `via` and `header` out"
                            .to_owned(),
                    )
                } else {
                    None
                }
            }
        }
    }
}
