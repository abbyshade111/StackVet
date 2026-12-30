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

/// Whether a file's name says it could be one, so that its text is worth reading.
pub fn may_be_one(file_name: &str) -> bool {
    is_wrangler(file_name)
        || [".service", ".yml", ".yaml", ".toml"]
            .iter()
            .any(|end| file_name.ends_with(end))
}

/// What the file is, if it is one of these.
pub fn kind(relative: &str, text: &str) -> Option<&'static str> {
    let name = relative.rsplit('/').next().unwrap_or(relative);
    if is_wrangler(name) {
        return Some("Cloudflare wrangler configuration");
    }
    if name.ends_with(".service") {
        let has = |start: &str| {
            text.lines()
                .any(|line| line.trim_start().starts_with(start))
        };
        // A D-Bus service file ends the same way, and says `[D-BUS Service]`.
        return (has("[Service]") && has("Exec")).then_some("systemd service");
    }
    is_traefik(relative, name, text).then_some("Traefik configuration")
}

/// Traefik's settings of its own (`traefik.yml`), or the routes it is told to read, which can have any name.
fn is_traefik(relative: &str, name: &str, text: &str) -> bool {
    let toml = name.ends_with(".toml");
    if !toml && !name.ends_with(".yml") && !name.ends_with(".yaml") {
        return false;
    }
    let tops: Vec<&str> = text
        .lines()
        .filter_map(|line| {
            if toml {
                line.trim().strip_prefix('[')?.split([']', '.']).next()
            } else {
                line.split_once(':').map(|(key, _)| key)
            }
        })
        .collect();
    let top = |key: &str| tops.iter().any(|top| top.eq_ignore_ascii_case(key));
    let routes = ["http", "tcp", "udp"].iter().any(|kind| top(kind))
        && text.lines().any(|line| {
            let line = line.trim();
            line == "routers:" || line.contains(".routers.") || line.contains(".routers]")
        });
    let named = name.to_ascii_lowercase().starts_with("traefik")
        || relative
            .split('/')
            .any(|part| part.eq_ignore_ascii_case("traefik"));
    // `entryPoints` is a word of Traefik's own.
    routes
        || top("entryPoints")
        || (named
            && ["providers", "certificatesResolvers", "api", "http", "tls"]
                .iter()
                .any(|key| top(key)))
}
