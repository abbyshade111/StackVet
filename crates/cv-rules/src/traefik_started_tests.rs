//! Traefik started by systemd, by Amazon ECS, and by a Dockerfile's own command (backlog 1067; ADR-157, Later,
//! 31 December 2026). The words each hands the program are those a compose file's `command` holds, and are read as those are.

use crate::passed_on_nginx_tests::{holds, named, run, said};
use crate::traefik_tests::{API, all, checked, one, unknown};

const FLAGS: &str = "--providers.docker --entrypoints.web.address=:80";
const HEADERS: &str = "cv.traefik-forwarded-headers";

/// One word of a command to a line, as YAML's list.
fn listed(flags: &str) -> String {
    flags
        .split_whitespace()
        .map(|f| format!("            - \"{f}\"\n"))
        .collect()
}

fn service(starts: &str, more: &str) -> String {
    format!("[Unit]\nDescription=Traefik\n\n[Service]\n{more}ExecStart={starts}\nUser=traefik\n")
}

fn of_systemd(starts: &str, more: &str) -> String {
    one(API, &[("deploy/traefik.service", &service(starts, more))])
}

fn task(image: &str, flags: &str, more: &str) -> String {
    format!(
        "Resources:\n  Edge:\n    Type: AWS::ECS::TaskDefinition\n    Properties:\n      ContainerDefinitions:\n        \
         - Name: edge\n          Image: {image}\n{more}          Command:\n{}",
        listed(flags)
    )
}

fn dockerfile(lines: &str) -> String {
    format!("FROM traefik:v3.8\n{lines}\n")
}

fn of_dockerfile(lines: &str) -> String {
    one(API, &[("edge/Dockerfile", &dockerfile(lines))])
}

#[test]
fn a_dashboard_opened_by_a_systemd_service_is_a_finding() {
    for starts in [
        format!("/usr/local/bin/traefik {FLAGS} --api.insecure=true"),
        format!("-/usr/bin/traefik {FLAGS} \\\n  --api.insecure"),
        format!("/usr/bin/traefik {FLAGS} \"--api.insecure=true\""),
    ] {
        let said = of_systemd(&starts, "");
        assert!(
            said.starts_with("finding true deploy/traefik.service:"),
            "{starts}: {said}"
        );
    }
    let by_env = of_systemd(
        "/usr/bin/traefik",
        "Environment=TRAEFIK_API_INSECURE=true\n",
    );
    assert_eq!(by_env, "finding true deploy/traefik.service:5");
}

/// A service in a container holds its own files, and a computer's are not in the folder.
#[test]
fn a_systemd_service_that_looks_closed_is_not_credited() {
    let starts = format!("/usr/bin/traefik {FLAGS}");
    unknown(&of_systemd(&starts, ""), "a settings file on that computer");
    unknown(
        &of_systemd(&format!("{starts} --api.insecure=false"), ""),
        "a settings file on that computer",
    );
    let file = "/usr/bin/traefik --configfile=/etc/traefik/edge.yml --api.insecure=true";
    unknown(
        &of_systemd(file, ""),
        "`--configfile` names a settings file",
    );
    // A flag beside variables is the only one of the two Traefik reads.
    let both = of_systemd(&starts, "Environment=TRAEFIK_API_INSECURE=true\n");
    unknown(&both, "a settings file on that computer");
}

#[test]
fn a_drop_in_can_start_traefik_another_way() {
    let base = service(&format!("/usr/bin/traefik {FLAGS} --api.insecure=true"), "");
    let drop =
        format!("[Service]\nExecStart=\nExecStart=/usr/bin/traefik {FLAGS} --api.insecure=false\n");
    let opens =
        format!("[Service]\nExecStart=\nExecStart=/usr/bin/traefik {FLAGS} --api.insecure\n");
    let place = "deploy/traefik.service.d/flags.conf";
    unknown(
        &one(API, &[("deploy/traefik.service", &base), (place, &drop)]),
        "a settings file on that computer",
    );
    let closed = base.replace("=true", "=false");
    let said = one(API, &[("deploy/traefik.service", &closed), (place, &opens)]);
    assert_eq!(said, "finding true deploy/traefik.service.d/flags.conf:3");
}

#[test]
fn a_service_that_is_not_traefik_is_passed_over() {
    for starts in [
        "/usr/bin/caddy run --api.insecure=true",
        "/bin/sh -c \"traefik --api.insecure=true\"",
        "/usr/bin/traefik-bouncer --api.insecure=true",
    ] {
        let said = all(API, &[("app.service", &service(starts, ""))]);
        assert!(said.is_empty(), "{starts}: {said:?}");
    }
}

#[test]
fn a_traefik_in_an_ecs_task_is_read_the_same_way() {
    let open = task("traefik:v3.8", &format!("{FLAGS} --api.insecure=true"), "");
    let files = [("template.yaml", open.as_str())];
    assert!(
        one(API, &files).starts_with("finding true template.yaml:"),
        "{}",
        one(API, &files)
    );
    let closed = task("traefik:v3.8", FLAGS, "");
    assert!(one(API, &[("template.yaml", &closed)]).starts_with("credit by traefik.api_insecure"));
    let mounted = "          MountPoints: [{ContainerPath: /etc/traefik, SourceVolume: conf}]\n";
    let mounted = task("traefik:v3.8", FLAGS, mounted);
    unknown(
        &one(API, &[("template.yaml", &mounted)]),
        "mounted at `/etc/traefik`",
    );
    let headers = format!("{FLAGS} --entrypoints.web.forwardedheaders.insecure=true");
    let believes = task("traefik:v3.8", &headers, "");
    assert!(one(HEADERS, &[("template.yaml", &believes)]).starts_with("finding "));
    let other = task("ghcr.io/acme/web:1", "--port=80", "");
    assert!(all(API, &[("template.yaml", &other)]).is_empty());
}

#[test]
fn a_dockerfile_that_starts_traefik_is_read_the_same_way() {
    let open =
        "CMD [\"--providers.docker\", \"--entrypoints.web.address=:80\", \"--api.insecure=true\"]";
    assert_eq!(of_dockerfile(open), "finding true edge/Dockerfile:2");
    let closed = "CMD [\"--providers.docker\", \"--entrypoints.web.address=:80\"]";
    assert_eq!(of_dockerfile(closed), "credit by traefik.api_insecure");
    let by_env = "ENV TRAEFIK_API_INSECURE=true";
    assert_eq!(of_dockerfile(by_env), "finding true edge/Dockerfile:2");
    let entry = format!(
        "ENTRYPOINT [\"traefik\", \"{}\"]",
        FLAGS.replace(' ', "\", \"") + "\", \"--api.insecure"
    );
    assert_eq!(of_dockerfile(&entry), "finding true edge/Dockerfile:2");
}

/// Each looks closed, and may be open.
#[test]
fn a_dockerfile_whose_flags_may_not_count_is_not_credited() {
    let closed = "CMD [\"--providers.docker\", \"--entrypoints.web.address=:80\"]";
    for copied in [
        "COPY traefik.yml /etc/traefik/traefik.yml",
        "COPY conf/ /etc/traefik/",
        "COPY --chown=1:1 traefik.yml /etc/traefik/",
        "COPY [\"traefik.yml\", \"/etc/traefik/\"]",
        "COPY traefik.toml /",
        "ADD etc.tar.gz /etc/",
        "COPY . .",
    ] {
        let said = of_dockerfile(&format!("{copied}\n{closed}"));
        unknown(&said, "copied to `");
    }
    let harmless = of_dockerfile(&format!("COPY certs/ /certs/\n{closed}"));
    assert_eq!(harmless, "credit by traefik.api_insecure");
    let compose = "services:\n  edge:\n    build: edge\n    command: [\"--api.insecure=true\", \"--providers.docker\"]\n";
    let text = dockerfile(closed);
    let said = all(
        API,
        &[("edge/Dockerfile", &text), ("compose.yaml", compose)],
    );
    let own = said
        .iter()
        .find(|s| s.contains("the Dockerfile"))
        .expect("the Dockerfile's own");
    assert!(
        own.contains("starts it with a command of its own"),
        "{said:#?}"
    );
}

#[test]
fn a_dockerfile_of_another_program_is_passed_over() {
    for text in [
        "FROM node:22\nCMD [\"node\", \"--api.insecure=true\"]\n",
        "FROM traefik:v3.8 AS edge\nCMD [\"--api.insecure=true\"]\nFROM node:22\nCOPY --from=edge /x /x\nCMD [\"node\"]\n",
        "FROM traefik:v3.8\n",
    ] {
        let said = all(API, &[("Dockerfile", text)]);
        assert!(said.is_empty(), "{text}: {said:?}");
    }
}

/// The routes such a Traefik reads from the folder's files are followed too.
#[test]
fn routes_are_followed_for_a_traefik_a_dockerfile_starts() {
    let start = dockerfile(
        "CMD [\"--entrypoints.web.address=:80\", \"--providers.file.directory=/routes\", \
         \"--entrypoints.web.http.middlewares=who@file\"]",
    );
    let routes = "http:\n  routers:\n    app:\n      rule: x\n      service: app\n  services:\n    app:\n      \
                  loadBalancer: {servers: [{url: \"http://web:8000\"}]}\n  middlewares:\n    who:\n      forwardAuth: \
                  {address: \"http://login:9000\", authResponseHeaders: [X-User]}\n";
    let with = |start: &str| {
        said(&run(
            &[("edge/Dockerfile", start), ("routes/app.yml", routes)],
            named("X-User"),
        ))
    };
    holds(
        "through the entry point",
        &with(&start),
        "credit routes/app.yml:",
        "",
    );
    let bare = start
        .replace("who@file", "no@file")
        .replace(", \"--entrypoints.web.http.middlewares=no@file\"", "");
    holds("without", &with(&bare), "finding routes/app.yml:4", "");
}

/// What was read of a Traefik is not listed as passed over too.
#[test]
fn what_starts_traefik_is_not_said_to_be_read_past() {
    let open = task("traefik:v3.8", FLAGS, "");
    let text = dockerfile("CMD [\"--api.insecure=true\"]");
    let checked = checked(&[("template.yaml", &open), ("edge/Dockerfile", &text)]);
    let past: Vec<_> = checked.read_past.iter().flat_map(|p| &p.settings).collect();
    assert!(
        !past
            .iter()
            .any(|s| s.eq_ignore_ascii_case("command") || *s == "CMD"),
        "{past:?}"
    );
}
