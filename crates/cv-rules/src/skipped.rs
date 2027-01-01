//! What a file sets that no rule here speaks of, for the readers that looked for their own settings and passed over the
//! rest without a word (backlog 1082): nginx's and Caddy's directives, Traefik's settings, a hosting platform's, and
//! the Kubernetes objects that run nothing. Each is named once for its file, by its name alone and never its value,
//! which can be a password.
//!
//! What a rule reads is left out, and so is what says only where a request goes, such as nginx's `server_name` or a
//! route's rule. A name the person chose, such as a router's or a middleware's, is written `*`.

use crate::platforms::{self, Kind, PlatformFile};
use crate::terraform_source::read_past;
use crate::traefik::{From, Setting, Source};
use crate::traefik_rules::of_a_connection;
use crate::{Directive, Folder, ReadPast, kubernetes, nginx};
use serde_json::Value as Json;
use sv_yaml::Value;

/// The names found in one file, with the line of the first.
#[derive(Default)]
struct Named {
    line: Option<usize>,
    names: Vec<String>,
}

impl Named {
    fn add(&mut self, name: String, line: usize) {
        self.line.get_or_insert(line);
        if !self.names.contains(&name) {
            self.names.push(name);
        }
    }

    /// Says them of this part of the file, with what is said of it already.
    fn say(self, out: &mut Vec<ReadPast>, file: &str, part: &str) {
        let Some(line) = self.line else { return };
        match out.iter_mut().find(|p| p.file == file && p.part == part) {
            Some(said) => {
                said.line = said.line.min(line);
                for name in self.names {
                    if !said.settings.contains(&name) {
                        said.settings.push(name);
                    }
                }
            }
            None => read_past(out, file, part.to_owned(), line, self.names),
        }
    }
}

/// Names what the folder's own readers left, once every file is read: whether an nginx file is here to be included, and
/// what Traefik was found to be started with, is known only then.
pub(crate) fn name(folder: &mut Folder) {
    let mut out = std::mem::take(&mut folder.read_past);
    for (file, directives) in &folder.nginx {
        let mut named = Named::default();
        of_nginx(folder, file, directives, &mut named);
        named.say(&mut out, file, "the nginx configuration");
    }
    for (file, top) in &folder.caddyfiles {
        let mut named = Named::default();
        of_caddy(top, &mut named);
        named.say(&mut out, file, "the Caddyfile");
    }
    for file in &folder.platforms {
        let mut named = Named::default();
        of_platform(file, &mut named);
        let part = format!("the {} configuration", file.kind.name());
        named.say(&mut out, &file.file, &part);
    }
    for source in &folder.traefik {
        let mut named = Named::default();
        for setting in &source.settings {
            if let Some(name) = of_traefik(source, setting) {
                named.add(name, setting.line);
            }
        }
        // A label is the service's, and is named among what else the service sets.
        if let (From::Labels, Some(service)) = (source.from, source.service()) {
            for name in &mut named.names {
                *name = format!("labels: traefik.{name}");
            }
            named.say(
                &mut out,
                &source.file,
                &format!("compose service `{service}`"),
            );
            continue;
        }
        // Its name ends with the file, which is said beside it.
        let part = source.name.strip_suffix(&format!(" in {}", source.file));
        named.say(&mut out, &source.file, part.unwrap_or(&source.name));
    }
    // An `Ingress` that Traefik serves was read for its route. Whose it is was known only once every file was read.
    for (file, line) in &folder.cluster.not_traefiks {
        let mut named = Named::default();
        named.add("Ingress".to_owned(), *line);
        named.say(&mut out, file, OBJECTS);
    }
    folder.read_past = out;
}

// ---- nginx ------------------------------------------------------------------------------------------------------

/// The blocks that hold directives of nginx's own. What is in any other is a list of its own kind, such as the names of
/// a `map` or the words of a program, and holds no setting.
const NGINX_BLOCKS: [&str; 7] = [
    "http", "server", "location", "if", "events", "stream", "mail",
];

/// What the rules read: `listen` and `ssl` say whether a server uses TLS.
const NGINX_READ: [&str; 5] = [
    "server_tokens",
    "ssl_protocols",
    "listen",
    "ssl",
    "proxy_set_header",
];

/// What says only where a request goes, or what a word written elsewhere stands for.
const NGINX_ROUTES: [&str; 21] = [
    "server_name",
    "upstream",
    "proxy_pass",
    "proxy_redirect",
    "fastcgi_pass",
    "fastcgi_index",
    "fastcgi_split_path_info",
    "uwsgi_pass",
    "scgi_pass",
    "grpc_pass",
    "memcached_pass",
    "try_files",
    "return",
    "rewrite",
    "index",
    "error_page",
    "break",
    "map",
    "geo",
    "split_clients",
    "set",
];

fn of_nginx(folder: &Folder, file: &str, directives: &[Directive], out: &mut Named) {
    for d in directives {
        let name = d.name.as_str();
        match &d.block {
            Some(block) if NGINX_BLOCKS.contains(&name) => of_nginx(folder, file, block, out),
            // One that is here is read, and named, as a file of its own.
            None if name == "include" => {
                let pattern = d.args.first().map_or("", String::as_str);
                let here = nginx::included(&folder.nginx, file, directives, pattern);
                if here.is_empty() && !nginx::is_parameters_file(pattern) {
                    out.add(format!("include {pattern}"), d.line);
                }
            }
            // `types` is the list that `mime.types` holds.
            Some(_) if name == "types" => {}
            _ if NGINX_READ.contains(&name) || NGINX_ROUTES.contains(&name) => {}
            _ => out.add(name.to_owned(), d.line),
        }
    }
}

// ---- Caddy ------------------------------------------------------------------------------------------------------

/// The directives that only hold others.
const CADDY_BLOCKS: [&str; 4] = ["handle", "handle_path", "route", "handle_errors"];

/// The directives whose own settings are named, by the directive's name and theirs. What is in any other block is named
/// as the block alone: it can be a list of the person's own words, such as the names that may sign in.
const CADDY_OPENED: [&str; 6] = [
    "reverse_proxy",
    "reverse_proxy.transport",
    "php_fastcgi",
    "forward_auth",
    "tls",
    "servers",
];

/// What the rules read, and what says only where a request goes.
const CADDY_LEFT_OUT: [&str; 35] = [
    // Read.
    "auto_https",
    "tls.protocols",
    "request_header",
    "invoke",
    "reverse_proxy.header_up",
    "php_fastcgi.header_up",
    "forward_auth.header_up",
    "forward_auth.copy_headers",
    // Where a request goes, and what a word stands for.
    "order",
    "http_port",
    "https_port",
    "default_bind",
    "bind",
    "redir",
    "rewrite",
    "uri",
    "method",
    "try_files",
    "respond",
    "error",
    "abort",
    "map",
    "vars",
    "reverse_proxy.to",
    "reverse_proxy.dynamic",
    "reverse_proxy.lb_policy",
    "reverse_proxy.lb_retries",
    "reverse_proxy.lb_try_duration",
    "reverse_proxy.lb_try_interval",
    "reverse_proxy.method",
    "reverse_proxy.rewrite",
    "php_fastcgi.index",
    "php_fastcgi.split",
    "php_fastcgi.try_files",
    "forward_auth.uri",
];

fn of_caddy(top: &[Directive], out: &mut Named) {
    let snippets: Vec<&str> = top
        .iter()
        .filter_map(|d| d.name.strip_prefix('(')?.strip_suffix(')'))
        .collect();
    for d in top {
        match &d.block {
            // The global options, a snippet, a named route, or a site: what is in it counts, and not its name.
            Some(block) => caddy_block(block, "", &snippets, out),
            None => caddy_block(std::slice::from_ref(d), "", &snippets, out),
        }
    }
}

fn caddy_block(block: &[Directive], within: &str, snippets: &[&str], out: &mut Named) {
    for d in block {
        if d.name.starts_with('@') {
            continue;
        }
        if d.name == "import" {
            // A file, whose settings are read nowhere here.
            let named = d.args.first().map_or("", String::as_str);
            if !snippets.contains(&named) {
                out.add(format!("import {named}"), d.line);
            }
            continue;
        }
        let name = match within {
            "" => d.name.clone(),
            within => format!("{within}.{}", d.name),
        };
        let inner = d.block.as_deref().unwrap_or(&[]);
        if within.is_empty() && CADDY_BLOCKS.contains(&name.as_str()) {
            caddy_block(inner, within, snippets, out);
        } else if CADDY_OPENED.contains(&name.as_str()) {
            // `tls internal`, and a certificate's files, are settings themselves.
            if name == "tls" && !d.args.is_empty() {
                out.add(name.clone(), d.line);
            }
            caddy_block(inner, &name, snippets, out);
        } else if !CADDY_LEFT_OUT.contains(&name.as_str()) {
            out.add(name, d.line);
        }
    }
}

// ---- The hosting platforms --------------------------------------------------------------------------------------

/// The parts of a platform's file whose own settings are named, and what is left out of each: what the rules read, and
/// what says only where a request goes or what the app is called.
fn platform_lists(kind: Kind) -> (&'static [&'static str], &'static [&'static str]) {
    match kind {
        Kind::Fly => (
            &[
                "http_service",
                "http_service.tls_options",
                "services",
                "services.ports",
                "services.ports.tls_options",
            ],
            &[
                "app",
                "primary_region",
                "http_service.force_https",
                "http_service.internal_port",
                "http_service.processes",
                "http_service.tls_options.versions",
                "services.internal_port",
                "services.protocol",
                "services.processes",
                "services.ports.port",
                "services.ports.start_port",
                "services.ports.end_port",
                "services.ports.handlers",
                "services.ports.force_https",
                "services.ports.tls_options.versions",
            ],
        ),
        Kind::Render => (
            &["services", "databases"],
            &[
                "services.type",
                "services.name",
                "services.headers",
                "services.routes",
                "services.domains",
                "services.ipAllowList",
                "databases.name",
                "databases.ipAllowList",
            ],
        ),
        Kind::Vercel => (
            &["images"],
            &[
                "$schema",
                "version",
                "name",
                "headers",
                "rewrites",
                "redirects",
                "routes",
                "cleanUrls",
                "trailingSlash",
                "images.dangerouslyAllowSVG",
                "images.contentSecurityPolicy",
            ],
        ),
        Kind::Netlify => (&["build"], &["headers", "redirects"]),
    }
}

fn of_platform(file: &PlatformFile, out: &mut Named) {
    let (opened, left_out) = platform_lists(file.kind);
    let mut names = Vec::new();
    unnamed(&file.doc, "", opened, left_out, &mut names);
    let some = |list: &str, asked: &dyn Fn(&Json) -> bool| {
        file.doc
            .get(list)
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .any(asked)
    };
    // A rule asks who may reach a data store, and none asks it of an app.
    let of_an_app = |s: &Json| {
        s.get("ipAllowList").is_some() && s["type"] != "keyvalue" && s["type"] != "redis"
    };
    if file.kind == Kind::Render && some("services", &of_an_app) {
        names.push("services.ipAllowList".to_owned());
    }
    if file.kind == Kind::Vercel && some("routes", &|r| r.get("headers").is_some()) {
        names.push("routes.headers".to_owned());
    }
    // Of the headers a rule reads one.
    names.extend(
        platforms::headers(file)
            .into_iter()
            .filter(|(name, _, _)| !name.eq_ignore_ascii_case("strict-transport-security"))
            .map(|(name, _, _)| format!("headers: {name}")),
    );
    let mut found: Vec<(usize, String)> = names
        .into_iter()
        .map(|name| {
            let key = name.rsplit(['.', ' ']).next().unwrap_or(&name);
            (written_at(&file.text, key), name)
        })
        .collect();
    found.sort_by_key(|(line, _)| *line);
    for (line, name) in found {
        out.add(name, line);
    }
}

/// The first line that writes this word whole, outside a comment.
fn written_at(text: &str, word: &str) -> usize {
    let part_of_one = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    text.lines()
        .position(|line| {
            !line.trim_start().starts_with('#')
                && line.match_indices(word).any(|(at, _)| {
                    let before = line.get(..at).unwrap_or_default();
                    let after = line.get(at + word.len()..).unwrap_or_default();
                    !before.ends_with(part_of_one) && !after.starts_with(part_of_one)
                })
        })
        .map_or(1, |at| at + 1)
}

/// Each name in a map, and in each map of a list, that is on neither list, by the way to it.
fn unnamed(value: &Json, within: &str, opened: &[&str], left_out: &[&str], out: &mut Vec<String>) {
    match value {
        Json::Array(items) => {
            for item in items {
                unnamed(item, within, opened, left_out, out);
            }
        }
        Json::Object(pairs) => {
            for (name, value) in pairs {
                let name = match within {
                    "" => name.clone(),
                    within => format!("{within}.{name}"),
                };
                if opened.contains(&name.as_str()) && (value.is_object() || value.is_array()) {
                    unnamed(value, &name, opened, left_out, out);
                } else if !left_out.contains(&name.as_str()) {
                    out.push(name);
                }
            }
        }
        _ => {}
    }
}

// ---- Traefik ----------------------------------------------------------------------------------------------------

/// The settings the rules read, and those that say only where a request goes, each with all that is under it. `*`
/// stands for a name the person chose.
const TRAEFIK_LEFT_OUT: &[&[&str]] = &[
    // Read.
    &["enable"],
    &["api", "insecure"],
    &["entryPoints", "*", "address"],
    &["entryPoints", "*", "asDefault"],
    &["entryPoints", "*", "forwardedHeaders", "insecure"],
    &["entryPoints", "*", "forwardedHeaders", "trustedIPs"],
    &["entryPoints", "*", "proxyProtocol", "insecure"],
    &["entryPoints", "*", "proxyProtocol", "trustedIPs"],
    &["entryPoints", "*", "http", "tls"],
    &["entryPoints", "*", "http", "middlewares"],
    &["entryPoints", "*", "http", "aliasHeadersStrategy"],
    &["providers", "file"],
    &["providers", "*", "exposedByDefault"],
    &["providers", "kubernetesCRD", "allowCrossNamespace"],
    &["providers", "kubernetesCRD", "ingressClass"],
    &["providers", "kubernetesIngress", "ingressClass"],
    &["tls", "certificates"],
    &["tls", "options", "*", "minVersion"],
    &["http", "middlewares", "*", "chain"],
    &["http", "middlewares", "*", "forwardAuth", "address"],
    &[
        "http",
        "middlewares",
        "*",
        "forwardAuth",
        "authResponseHeaders",
    ],
    &[
        "http",
        "middlewares",
        "*",
        "forwardAuth",
        "authResponseHeadersRegex",
    ],
    &[
        "http",
        "middlewares",
        "*",
        "headers",
        "customRequestHeaders",
    ],
    // Where a request goes.
    &["http", "middlewares", "*", "addPrefix"],
    &["http", "middlewares", "*", "stripPrefix"],
    &["http", "middlewares", "*", "stripPrefixRegex"],
    &["http", "middlewares", "*", "replacePath"],
    &["http", "middlewares", "*", "replacePathRegex"],
    &["http", "middlewares", "*", "redirectRegex"],
    &["http", "middlewares", "*", "redirectScheme"],
    &["entryPoints", "*", "http", "redirections"],
    &["http", "routers", "*", "entryPoints"],
    &["http", "routers", "*", "rule"],
    &["http", "routers", "*", "ruleSyntax"],
    &["http", "routers", "*", "priority"],
    &["http", "routers", "*", "service"],
    &["http", "routers", "*", "middlewares"],
    &["http", "routers", "*", "parentRefs"],
    &["http", "routers", "*", "tls"],
    &["http", "services", "*", "loadBalancer", "server"],
    &["http", "services", "*", "loadBalancer", "servers"],
    &["http", "services", "*", "loadBalancer", "serversTransport"],
    &["http", "services", "*", "weighted"],
    &["http", "services", "*", "mirroring"],
    &["http", "services", "*", "failover"],
    &["http", "services", "*", "highestRandomWeight"],
    &["http", "services", "*", "middlewares"],
    &["tcp", "routers"],
    &["tcp", "services"],
    &["udp"],
    &["docker", "network"],
    &["swarm", "network"],
];

/// How far a name is written out: past it are the person's own words, or more than a list to read can hold. An empty
/// word stands for any, written as it is.
const TRAEFIK_CUT: &[&[&str]] = &[
    &["http", "middlewares", "*", "forwardAuth", ""],
    &["http", "middlewares", "*", "headers", ""],
    &["http", "services", "*", "loadBalancer", ""],
    &["http", "", "*", ""],
    &["tcp", "", "*", ""],
    &["tls", "options", "*", ""],
    &["tls", "stores", "*", ""],
    &["entryPoints", "*", "forwardedHeaders", ""],
    &["entryPoints", "*", "proxyProtocol", ""],
    &["entryPoints", "*", "http", ""],
    &["entryPoints", "*", ""],
    &["certificatesResolvers", "*", ""],
    &["experimental", "plugins"],
    &["experimental", "localPlugins"],
    &["providers", "", ""],
];

/// The name of a setting of Traefik's that no rule speaks of, or `None`.
fn of_traefik(source: &Source, setting: &Setting) -> Option<String> {
    // An object's settings are what the reader wrote in its place, but for a middleware's, which are its own.
    if source.from == From::Object && !source.name.starts_with("Middleware `") {
        return None;
    }
    // The place of an item in a list says nothing.
    let path: Vec<&str> = setting
        .path
        .iter()
        .map(|part| part.split('[').next().unwrap_or(part))
        .filter(|part| !part.is_empty())
        .collect();
    let starts = |asked: &[&str]| {
        path.len() >= asked.len()
            && path
                .iter()
                .zip(asked)
                .all(|(own, asked)| matches!(*asked, "*" | "") || own.eq_ignore_ascii_case(asked))
    };
    // One written with nothing under it, such as `providers: docker: {}`, says only that the thing is there.
    let only_there = TRAEFIK_LEFT_OUT
        .iter()
        .chain(TRAEFIK_CUT)
        .any(|asked| asked.len() > path.len() && asked.get(..path.len()).is_some_and(starts));
    if path.is_empty()
        || only_there
        || of_a_connection(source, setting)
        || TRAEFIK_LEFT_OUT.iter().any(|asked| starts(asked))
    {
        return None;
    }
    let cut = TRAEFIK_CUT.iter().find(|cut| starts(cut));
    Some(match cut {
        // A log, a trace, or a count: what it is and one setting of it.
        None => path.iter().take(2).copied().collect::<Vec<_>>().join("."),
        Some(cut) => cut
            .iter()
            .zip(&path)
            .map(|(asked, own)| if *asked == "*" { "*" } else { *own })
            .collect::<Vec<_>>()
            .join("."),
    })
}

// ---- Kubernetes -------------------------------------------------------------------------------------------------

const OBJECTS: &str = "the Kubernetes file";

/// What a manifest holds beside the workloads: each kind of object `cv` does not read, once, and what is set in one of
/// Traefik's that it reads in part. A middleware's settings are named with the rest of Traefik's.
pub(crate) fn objects(documents: &[Value]) -> Vec<(String, usize, Vec<String>)> {
    let mut kinds = Named::default();
    let mut out = Vec::new();
    for document in documents {
        let text = |key: &str| document.get(key).and_then(Value::text);
        // A kind that Helm fills in is named among what was read in part.
        let Some(kind) = text("kind").filter(|kind| !crate::helm::marked(kind)) else {
            continue;
        };
        if kubernetes::way_to_pod(kind).is_some() {
            continue;
        }
        let line = document.line().unwrap_or(1);
        let group = text("apiVersion").and_then(|v| v.split('/').next());
        let traefiks = matches!(group, Some("traefik.io" | "traefik.containo.us"));
        if traefiks && let Some((opened, left_out)) = object_lists(kind) {
            let mut names = Vec::new();
            if let Some(spec) = document.get("spec").filter(|_| kind != "Middleware") {
                unnamed(
                    &platforms::yaml_to_json(spec),
                    "",
                    opened,
                    left_out,
                    &mut names,
                );
            }
            let called = document
                .get("metadata")
                .and_then(|m| m.get("name"))
                .and_then(Value::text)
                .unwrap_or("unnamed");
            let mut named = Named::default();
            for name in names {
                named.add(name, line);
            }
            out.push((format!("{kind} `{called}`"), line, named.names));
            continue;
        }
        // Read to tell whose an `Ingress` is, as [`name`] does last.
        if group == Some("networking.k8s.io") && kind == "IngressClass"
            || matches!(group, Some("networking.k8s.io" | "extensions")) && kind == "Ingress"
        {
            continue;
        }
        kinds.add(kind.to_owned(), line);
    }
    out.insert(
        0,
        (OBJECTS.to_owned(), kinds.line.unwrap_or(1), kinds.names),
    );
    out
}

/// What is opened in an object of Traefik's that `cv` reads, and what is left out: what it reads, and what says only
/// where a request goes. `None` for one it does not read.
fn object_lists(kind: &str) -> Option<(&'static [&'static str], &'static [&'static str])> {
    Some(match kind {
        "IngressRoute" | "IngressRouteTCP" => (
            &["routes", "routes.services"],
            &[
                "entryPoints",
                "ingressClassName",
                "parentRefs",
                "tls",
                "routes.kind",
                "routes.match",
                "routes.middlewares",
                "routes.priority",
                "routes.syntax",
                "routes.services.kind",
                "routes.services.middlewares",
                "routes.services.name",
                "routes.services.namespace",
                "routes.services.port",
                "routes.services.scheme",
                "routes.services.serversTransport",
                "routes.services.strategy",
                "routes.services.weight",
            ],
        ),
        "TraefikService" => (
            &[],
            &["weighted", "highestRandomWeight", "mirroring", "failover"],
        ),
        "ServersTransport" => (&[], &["insecureSkipVerify", "spiffe"]),
        "ServersTransportTCP" => (&["tls"], &["tls.insecureSkipVerify", "spiffe"]),
        "TLSOption" => (&[], &["minVersion"]),
        "Middleware" => (&[], &[]),
        _ => return None,
    })
}
