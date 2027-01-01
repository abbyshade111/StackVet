//! Names that look like a sign-in check's and are on no list: `caldavAuth`, `requireRecentAuth`,
//! `isAuthenticatedOrSyncApiKey` (backlog 1075).
//!
//! A name is only where to look, here as everywhere in `removable`: `sv weaken` says something of a check only when the
//! page refused a stranger with it and did not without it. So a wrong guess costs one start of the app, and the words left
//! out are those of things that are no check at all: what limits how often, what begins a sign-in, and the opposite.

/// A word of these says that it is about being signed in.
const SIGNED_IN: &[&str] = &[
    "auth",
    "authed",
    "authenticate",
    "authenticated",
    "authentication",
    "jwt",
];

/// These say so only after a word that asks for it: `loginPage` is no check, and `requireAdminLogin` may be.
const AFTER_ASKING: &[&str] = &["login", "logged", "signed", "signin"];

const ASKING: &[&str] = &[
    "check", "enforce", "ensure", "is", "must", "needs", "require", "requires", "validate",
    "verify",
];

/// What a check may end with after the word.
const ENDS: &[&str] = &["guard", "middleware", "required"];

/// One of these words, and it is something else.
const SOMETHING_ELSE: &[&str] = &[
    // The opposite, or a check that lets a stranger through.
    "guest",
    "maybe",
    "no",
    "non",
    "not",
    "optional",
    "optionally",
    "skip",
    "try",
    "unless",
    "without",
    // What limits how often, and what writes down.
    "audit",
    "limit",
    "limiter",
    "log",
    "logger",
    "rate",
    // What answers, or holds pages.
    "controller",
    "handler",
    "options",
    "page",
    "route",
    "router",
    "routes",
    "status",
    // What begins or ends a sign-in, `o` being the first of `OAuth`.
    "begin",
    "callback",
    "complete",
    "finish",
    "init",
    "initiate",
    "o",
    "oauth",
    "oidc",
    "redirect",
    "saml",
    "sso",
    "start",
    "apple",
    "facebook",
    "github",
    "gitlab",
    "google",
    "microsoft",
    "twitter",
    // What only sets something up, or goes wrong.
    "attach",
    "clear",
    "config",
    "create",
    "error",
    "errors",
    "fail",
    "failure",
    "get",
    "load",
    "parse",
    "register",
    "set",
    "setup",
];

/// Whether a name, without what is before its last dot, looks like a sign-in check's.
pub(super) fn looks_like_one(name: &str) -> bool {
    let words = words(name);
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    let (Some(first), Some(last)) = (words.first(), words.last()) else {
        return false;
    };
    if has(SOMETHING_ELSE) {
        return false;
    }
    let asks = ASKING.contains(&first.as_str());
    has(SIGNED_IN)
        && (asks
            || first == "authenticate"
            || SIGNED_IN.contains(&last.as_str())
            || ENDS.contains(&last.as_str()))
        || asks && has(AFTER_ASKING)
}

/// `isAuthenticatedOrSyncApiKey` and `is_authenticated` in their words, in lower case; `verifyJWTToken` is three.
fn words(name: &str) -> Vec<String> {
    let all: Vec<char> = name.chars().collect();
    let mut out = vec![String::new()];
    for (n, c) in all.iter().enumerate() {
        let after_small = n > 0 && !all[n - 1].is_uppercase();
        let before_small = all.get(n + 1).is_some_and(|next| next.is_lowercase());
        if !c.is_alphanumeric() || c.is_uppercase() && (after_small || before_small) {
            out.push(String::new());
        }
        if c.is_alphanumeric()
            && let Some(word) = out.last_mut()
        {
            word.extend(c.to_lowercase());
        }
    }
    out.retain(|word| !word.is_empty());
    out
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
