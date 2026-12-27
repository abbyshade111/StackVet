//! What a run asks the owner of an app a proxy signs people in for (backlog 0823; ADR-171, point 6): nothing about
//! a sign-in form, which the app does not have, and everything else as for any app.

use super::*;

const BASE: &str = "manifest-version = 1\n[app]\nname = \"t\"\ndescription = \"\"\naudience = \"customers\"\n\
                    deployment = \"internet\"\n[stack]\nlanguages = [\"python\"]\n";
const BY_PROXY: &str = "[stack.auth]\nvia = \"proxy-header\"\nheader = \"Tailscale-User-Login\"\n";

fn needs(text: &str) -> Vec<&'static str> {
    let manifest = Manifest::parse(text, std::path::Path::new("stackvet.toml")).expect(text);
    run_needs(&manifest)
        .into_iter()
        .filter(|need| need.table == "[stack.run.users]")
        .map(|need| need.key)
        .collect()
}

#[test]
fn an_app_behind_a_proxy_is_not_asked_for_a_sign_in_form() {
    let own = needs(&format!(
        "{BASE}[capabilities]\nauth = true\nemail = true\n"
    ));
    // Setup: an app that signs people in itself is asked for each of these.
    for key in ["seed", "login", "logout", "reset", "private", "owned"] {
        assert!(own.contains(&key), "{key} in {own:?}");
    }
    let behind = needs(&format!(
        "{BASE}[capabilities]\nauth = true\nemail = true\n{BY_PROXY}"
    ));
    for key in ["seed", "login", "logout", "reset"] {
        assert!(!behind.contains(&key), "{key} in {behind:?}");
    }
    // Who may see and do what is asked of it as of any app.
    for key in ["private", "owned", "admin"] {
        assert!(behind.contains(&key), "{key} in {behind:?}");
    }
}
