//! What `cv` says of Traefik (backlog 1051). What Traefik makes of each kind of file, flag, and variable here was tried
//! on 3.8.3 itself on 30 December 2026, and what it accepts with no version of TLS set on 2.8.8, 2.10.7, and 2.11.0 too.

use crate::outcome::Outcome;
use crate::unit::Layer;
use crate::{Checked, check, defaults, traefik};
use sv_frameworks::scratch::Scratch;

pub fn checked(files: &[(&str, &str)]) -> Checked {
    let root = Scratch::new("cv-traefik");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    check(root.path(), &defaults::Table::load().unwrap())
}

pub const API: &str = "cv.traefik-api-open";
const CERTIFICATE: &str = "cv.traefik-certificate-unchecked";
const TLS: &str = "cv.traefik-tls-versions";

/// What one rule says of these files, a line for each thing it speaks of.
pub fn all(rule: &str, files: &[(&str, &str)]) -> Vec<String> {
    let checked = checked(files);
    checked
        .assessed
        .iter()
        .filter(|a| a.rule_id == rule)
        .map(|a| {
            let said = match &a.outcome {
                Outcome::SetSafe { value, at } => format!("credit {value} {}:{}", at.file, at.line),
                Outcome::SetUnsafe { value, at } => {
                    format!("finding {value} {}:{}", at.file, at.line)
                }
                Outcome::MissingDefaultSafe { defaults } => format!("credit by {}", defaults[0].id),
                Outcome::MissingDefaultUnsafe { defaults } => {
                    format!("finding by {}", defaults[0].id)
                }
                Outcome::Unknown { why } => format!("unknown: {why}"),
                other => panic!("{other:?}"),
            };
            format!("{}: {said}", a.unit)
        })
        .collect()
}

/// Which kind of thing [`all`] or [`one`] said: a setting that is made (`credit` and `finding`), one left out (`default
/// credit` and `default finding`), or `unknown`.
pub fn kind(said: &str) -> &'static str {
    let is = |what: &str| said.starts_with(what) || said.contains(&format!(": {what}"));
    match () {
        () if is("unknown: ") => "unknown",
        () if is("credit by ") => "default credit",
        () if is("finding by ") => "default finding",
        () if is("credit ") => "credit",
        () if is("finding ") => "finding",
        () => panic!("not what a rule says: {said}"),
    }
}

/// The one thing a rule says of these files, without what it is of.
pub fn one(rule: &str, files: &[(&str, &str)]) -> String {
    let said = all(rule, files);
    assert_eq!(said.len(), 1, "{said:#?}");
    said[0].split_once(": ").unwrap().1.to_owned()
}

/// Whether it is not assessed, for a reason that holds these words.
pub fn unknown(said: &str, why: &str) {
    assert!(
        said.starts_with("unknown: ") && said.contains(why),
        "{said}"
    );
}

/// A compose file whose one service runs Traefik 3.8, with `more` lines in it.
fn compose(more: &str) -> String {
    let more: String = more.lines().map(|l| format!("    {l}\n")).collect();
    format!("services:\n  edge:\n    image: traefik:v3.8\n{more}")
}

const FLAGS: &str = "command:\n  - --providers.docker=true\n  - --entrypoints.web.address=:80\n";

fn flags(more: &str) -> String {
    let more: String = more.split(' ').map(|f| format!("  - {f}\n")).collect();
    compose(&format!("{FLAGS}{more}"))
}

/// Traefik fills in no variable in a file of its own: a password's hash and a part of a pattern hold a `$` all the same.
#[test]
fn a_dollar_sign_that_is_no_variable_leaves_a_file_settled() {
    let file = |more: &str| {
        format!(
            "http:\n  middlewares:\n    who:\n      {more}\n  serversTransports:\n    shop:\n      \
             insecureSkipVerify: false\n"
        )
    };
    let says = |more: &str| one(CERTIFICATE, &[("routes.yml", &file(more))]);
    for more in [
        "basicAuth: {users: [\"ann:$2y$05$F1Y5uG6Q8pWz\", \"bob:$apr1$ruca84Hq$mbjd\"]}",
        "redirectRegex: {regex: \"^https://(.*)$\", replacement: \"https://www.${1}/$2\"}",
    ] {
        assert!(
            says(more).starts_with("credit false"),
            "{more}: {}",
            says(more)
        );
    }
    for more in [
        "basicAuth: {users: [\"ann:$2y$05$F1Y5, $BOB\"]}",
        "basicAuth: {users: [\"${USERS}\"]}",
        "basicAuth: {users: [\"$_USERS\"]}",
    ] {
        unknown(&says(more), "a part of routes.yml is decided");
    }
}

/// Labels hold no TLS option, so labels that may be more than is written leave the versions of TLS as they are.
#[test]
fn labels_from_elsewhere_say_nothing_of_tls() {
    let text = flags("--entrypoints.web.http.tls=true")
        + "  shop:\n    image: a\n    label_file: ./more\n    labels: [\"traefik.enable=true\"]\n";
    assert_eq!(
        one(TLS, &[("compose.yml", &text)]),
        "credit by traefik.tls_min_version"
    );
}

// ---- Which files are Traefik's ----------------------------------------------------------------------------------

#[test]
fn a_file_is_traefiks_by_what_it_holds_and_not_by_its_name_alone() {
    for (file, text, is) in [
        (
            "traefik.yml",
            "entryPoints:\n  web:\n    address: \":80\"\n",
            true,
        ),
        (
            "config/edge.toml",
            "[entryPoints.web]\n  address = \":80\"\n",
            true,
        ),
        ("traefik.toml", "[api]\n  insecure = true\n", true),
        ("traefik.toml", "api.insecure = true\n", true),
        (
            "dynamic/shop.yaml",
            "http:\n  routers:\n    shop:\n      rule: x\n",
            true,
        ),
        (
            "dynamic/shop.toml",
            "[http.routers.shop]\n  rule = \"x\"\n",
            true,
        ),
        (
            "dynamic/shop.yaml",
            "http:\n  serversTransports:\n    a:\n      x: y\n",
            true,
        ),
        (
            "dynamic/shop.yaml",
            "http:\n  middlewares:\n    a:\n      forwardAuth: {}\n",
            true,
        ),
        (
            "certs.yml",
            "tls:\n  options:\n    a:\n      minVersion: VersionTLS10\n",
            true,
        ),
        (
            "certs.toml",
            "[tls.options.a]\nminVersion = \"VersionTLS10\"\n",
            true,
        ),
        ("traefik/tls.yaml", "tls:\n  options: {}\n", true),
        (
            "parts/zip.yaml",
            "http:\n  middlewares:\n    a:\n      compress: {}\n",
            true,
        ),
        (
            "parts/shop.yaml",
            "http:\n  services:\n    a:\n      loadBalancer:\n",
            true,
        ),
        ("app.yaml", "http:\n  port: 80\n", false),
        ("app.yaml", "tls:\n  options: {}\n", false),
        ("traefik/notes.yaml", "about: the proxy\n", false),
        ("Cargo.toml", "[package]\nname = \"traefik\"\n", false),
        ("api.toml", "[api]\nurl = \"x\"\n", false),
        ("traefik.json", "{\"entryPoints\": {}}", false),
    ] {
        assert_eq!(traefik::is_one(file, text), is, "{file}: {text}");
    }
}

#[test]
fn a_file_that_is_read_is_named_as_read_and_one_that_cannot_be_says_why() {
    let checked = checked(&[
        (
            "traefik.yml",
            "entryPoints:\n  web:\n    address: \":80\"\n",
        ),
        ("edge/traefik.toml", "[entryPoints.web\naddress = 1\n"),
        (
            "edge/routes.yml",
            "http:\n  routers:\n{{ range $i := until 2 }}\n    a{{ $i }}: {rule: x, service: y}\n{{ end }}\n",
        ),
    ]);
    assert_eq!(checked.read, [(Layer::Traefik, "traefik.yml".to_owned())]);
    let why = |file: &str| {
        let unread = checked.unread.iter().find(|u| u.file == file);
        unread
            .unwrap_or_else(|| panic!("{:?}", checked.unread))
            .why
            .clone()
    };
    assert!(why("edge/traefik.toml").contains("not TOML"), "{checked:?}");
    assert!(why("edge/routes.yml").contains("template"), "{checked:?}");
}

// ---- The dashboard ----------------------------------------------------------------------------------------------

#[test]
fn a_file_that_opens_the_dashboard_is_a_finding_in_each_spelling_traefik_takes() {
    for (file, text, is) in [
        (
            "traefik.yml",
            "api:\n  insecure: true\n",
            "finding true traefik.yml:2",
        ),
        (
            "traefik.yml",
            "API:\n  Insecure: \"T\"\n",
            "finding true traefik.yml:2",
        ),
        (
            "traefik.yml",
            "api: {insecure: 1}\n",
            "finding true traefik.yml:1",
        ),
        (
            "traefik.toml",
            "[api]\n  insecure = true\n",
            "finding true traefik.toml:2",
        ),
        (
            "traefik.toml",
            "\napi.insecure = true\n",
            "finding true traefik.toml:2",
        ),
        (
            "traefik.yml",
            "api:\n  insecure: false\n",
            "credit false traefik.yml:2",
        ),
    ] {
        assert_eq!(one(API, &[(file, text)]), is, "{text}");
    }
    // A name with nothing after it is one Traefik passes over.
    let nothing = "api:\n  insecure:\nproviders:\n  docker: {}\n";
    assert_eq!(
        one(API, &[("traefik.yml", nothing)]),
        "credit by traefik.api_insecure"
    );
    // Traefik refuses to start with a word that is neither.
    let said = one(API, &[("traefik.yml", "api:\n  insecure: yes\n")]);
    unknown(&said, "traefik.yml line 2");
}

#[test]
fn a_dashboard_only_its_own_machine_reaches_is_neither_a_finding_nor_a_credit() {
    let on = |address: &str| {
        let text = format!(
            "api:\n  insecure: true\nentryPoints:\n  traefik:\n    address: \"{address}\"\n"
        );
        one(API, &[("traefik.yml", &text)])
    };
    for address in ["127.0.0.1:8080", "localhost:8080", "[::1]:8080"] {
        unknown(&on(address), "traefik.yml line 5");
    }
    for address in [":8080", "0.0.0.0:8080", "10.0.0.1:8080"] {
        assert_eq!(on(address), "finding true traefik.yml:2", "{address}");
    }
}

#[test]
fn with_nothing_set_the_dashboard_is_closed_only_where_the_file_is_known_to_be_for_traefik_2_or_later()
 {
    let plain = "api:\n  dashboard: true\n";
    // Traefik 1 opened its dashboard for `[api]` alone.
    unknown(
        &one(API, &[("traefik.yml", plain)]),
        "no image in this folder",
    );
    let with = |image: &str| {
        let text = format!("FROM {image}\n");
        one(API, &[("traefik.yml", plain), ("Dockerfile", &text)])
    };
    assert_eq!(with("traefik:v2.4"), "credit by traefik.api_insecure");
    assert_eq!(with("traefik:3"), "credit by traefik.api_insecure");
    unknown(&with("traefik:1.7"), "has not read");
    unknown(&with("traefik"), "names no version");
    // The name alone is another's image.
    unknown(&with("traefik/whoami:v1.10"), "no image in this folder");
    let provided = format!("{plain}providers:\n  docker: {{}}\n");
    assert_eq!(
        one(API, &[("traefik.yml", &provided)]),
        "credit by traefik.api_insecure"
    );
}

#[test]
fn a_file_of_routes_alone_says_nothing_of_the_dashboard() {
    let routes = "http:\n  routers:\n    a:\n      rule: x\n";
    assert_eq!(all(API, &[("traefik/a.yml", routes)]), [""; 0]);
}

// ---- A container that runs Traefik ------------------------------------------------------------------------------

#[test]
fn flags_open_the_dashboard_in_each_way_traefik_takes_them() {
    for flag in [
        "--api.insecure=true",
        "--api.insecure",
        "-api.insecure",
        "--API.Insecure=1",
        "\"--api.insecure=true\"",
    ] {
        let said = one(API, &[("compose.yml", &flags(flag))]);
        assert_eq!(said, "finding true compose.yml:7", "{flag}");
    }
    let text = compose("command: traefik --api.insecure --providers.docker");
    assert_eq!(
        one(API, &[("compose.yml", &text)]),
        "finding true compose.yml:4"
    );
    let text = compose("entrypoint: [/traefik]\ncommand: [\"--api.insecure\"]");
    assert_eq!(
        one(API, &[("compose.yml", &text)]),
        "finding true compose.yml:5"
    );
}

#[test]
fn of_a_flag_given_twice_the_last_counts_and_api_itself_can_be_off() {
    for (more, is) in [
        (
            "--api.insecure=true --api.insecure=false",
            "credit false compose.yml:8",
        ),
        (
            "--api.insecure=false --api.insecure=true",
            "finding true compose.yml:8",
        ),
        (
            "--api=false --api.insecure=true",
            "credit true, with `api` itself off compose.yml:8",
        ),
        (
            "--api=true --api.insecure=true",
            "finding true compose.yml:8",
        ),
        ("--api.dashboard=true", "credit by traefik.api_insecure"),
        // The word after a flag that takes one is its value.
        (
            "--log.level DEBUG --api.insecure",
            "finding true compose.yml:9",
        ),
    ] {
        assert_eq!(one(API, &[("compose.yml", &flags(more))]), is, "{more}");
    }
}

#[test]
fn a_flag_a_variable_decides_is_not_read_as_set_or_left_out() {
    let said = one(API, &[("compose.yml", &flags("--api.insecure=${OPEN}"))]);
    unknown(&said, "compose.yml line 7");
    let said = one(API, &[("compose.yml", &flags("${MORE}"))]);
    unknown(&said, "`${MORE}` on line 7");
    let said = one(API, &[("compose.yml", &flags("--${MORE}=true"))]);
    unknown(&said, "a variable stands for a flag");
    // What is written before it stands.
    let said = one(API, &[("compose.yml", &flags("--api.insecure ${MORE}"))]);
    assert_eq!(said, "finding true compose.yml:7");
}

#[test]
fn where_traefik_can_find_a_settings_file_its_flags_are_not_what_it_runs_with() {
    for (more, why) in [
        (
            "volumes: [\"./edge.yml:/etc/traefik/traefik.yml:ro\"]",
            "/etc/traefik/traefik.yml",
        ),
        ("volumes: [\"./traefik:/etc/traefik\"]", "`/etc/traefik`"),
        (
            "volumes: [\"./traefik.toml:/traefik.toml\"]",
            "`/traefik.toml`",
        ),
        (
            "volumes: [{type: bind, source: ./a, target: /etc/traefik/}]",
            "`/etc/traefik/`",
        ),
        (
            "configs: [{source: a, target: /etc/traefik/traefik.yaml}]",
            "traefik.yaml",
        ),
        ("working_dir: /srv\nvolumes: [\"./a:/srv\"]", "`/srv`"),
        ("volumes: [\"./a:${WHERE}\"]", "${WHERE}"),
    ] {
        for flag in ["--api.insecure", "--api.dashboard=true"] {
            let text = format!("{}    {}\n", flags(flag), more.replace('\n', "\n    "));
            unknown(&one(API, &[("compose.yml", &text)]), why);
        }
    }
    let named = flags("--api.insecure --configFile=/a.yml");
    unknown(&one(API, &[("compose.yml", &named)]), "--configfile");
    // Neither the socket, the certificates, nor a folder of routes is one.
    let more = "    volumes: [\"/var/run/docker.sock:/var/run/docker.sock\", \"./le:/letsencrypt\", \
                \"./routes:/etc/traefik/dynamic\", data]\n";
    let text = format!("{}{more}", flags("--api.insecure"));
    assert_eq!(
        one(API, &[("compose.yml", &text)]),
        "finding true compose.yml:7"
    );
}

#[test]
fn variables_count_only_where_there_are_no_flags() {
    let env =
        "environment:\n  TRAEFIK_API_INSECURE: \"true\"\n  TRAEFIK_PROVIDERS_DOCKER: \"true\"\n";
    assert_eq!(
        one(API, &[("compose.yml", &compose(env))]),
        "finding true compose.yml:5"
    );
    let list = "environment: [TRAEFIK_API_INSECURE=true]\n";
    assert_eq!(
        one(API, &[("compose.yml", &compose(list))]),
        "finding true compose.yml:4"
    );
    assert_eq!(
        one(API, &[("compose.yml", &compose(&format!("{env}{FLAGS}")))]),
        "credit by traefik.api_insecure"
    );
    let shell = "environment: [TRAEFIK_API_INSECURE, TRAEFIK_PROVIDERS_DOCKER=true]\n";
    unknown(&one(API, &[("compose.yml", &compose(shell))]), "line 4");
    let more = "environment: [TRAEFIK_PROVIDERS_DOCKER=true]\nenv_file: .env\n";
    unknown(&one(API, &[("compose.yml", &compose(more))]), "`env_file`");
}

#[test]
fn a_container_started_by_something_else_or_built_here_is_not_judged_by_its_flags() {
    let text = compose("entrypoint: [/start.sh]\ncommand: [\"--api.insecure\"]");
    unknown(
        &one(API, &[("compose.yml", &text)]),
        "`/start.sh` starts it",
    );
    let text =
        compose("command: sh -c \"traefik --api.insecure\"\nenvironment: [TRAEFIK_API=true]");
    unknown(&one(API, &[("compose.yml", &text)]), "`sh` starts it");
    let built = flags("--api.insecure").replace("image: traefik:v3.8", "build: ./edge");
    assert!(built.contains("build:"), "{built}");
    unknown(&one(API, &[("compose.yml", &built)]), "its image is built");
}

#[test]
fn a_container_that_is_not_traefik_or_gives_it_nothing_is_passed_over() {
    let other = "services:\n  edge:\n    image: traefik/whoami\n    command: [\"--port=80\"]\n";
    assert_eq!(all(API, &[("compose.yml", other)]), [""; 0]);
    // Nothing here names Traefik, and its flags are Traefik's all the same.
    let unnamed =
        "services:\n  edge:\n    build: ./edge\n    command: [\"--api\", \"--providers.docker\"]\n";
    unknown(&one(API, &[("compose.yml", unnamed)]), "its image is built");
    assert_eq!(
        all(API, &[("compose.yml", &compose("restart: always"))]),
        [""; 0]
    );
}

#[test]
fn what_was_read_of_a_traefik_is_not_said_to_be_read_past_and_the_same_of_another_service_is() {
    let text = format!(
        "{}    labels: [a=b]\n    restart: always\n  app:\n    image: shop\n    command: run\n    labels: \
         [traefik.http.routers.a.rule=x]\n",
        flags("--ping")
    );
    let checked = checked(&[("compose.yml", &text)]);
    let past: Vec<(&str, String)> = checked
        .read_past
        .iter()
        .map(|p| (p.part.as_str(), p.settings.join(" ")))
        .collect();
    assert_eq!(
        past,
        [
            ("compose service `edge`", "labels restart".to_owned()),
            ("compose service `app`", "command".to_owned()),
            // The command was read, and one flag in it has no rule (backlog 1082).
            ("Traefik in compose service `edge`", "ping".to_owned())
        ]
    );
}

#[test]
fn a_kubernetes_container_is_read_the_same_way() {
    let pod = |more: &str| {
        format!(
            "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: edge\nspec:\n  template:\n    spec:\n      \
             containers:\n        - name: traefik\n          image: traefik:v3.8\n{more}"
        )
    };
    let args = "          args:\n            - --api.insecure\n            - --providers.kubernetesingress\n";
    assert_eq!(
        all(API, &[("edge.yaml", &pod(args))]),
        [
            "Traefik in container `traefik` of Deployment `edge` in edge.yaml: finding true edge.yaml:12"
        ]
    );
    let mounted = format!(
        "{args}          volumeMounts:\n            - {{name: a, mountPath: /etc/traefik}}\n"
    );
    unknown(
        &one(API, &[("edge.yaml", &pod(&mounted))]),
        "`/etc/traefik`",
    );
    let env = "          env:\n            - {name: TRAEFIK_API_INSECURE, value: \"true\"}\n";
    assert_eq!(
        one(API, &[("edge.yaml", &pod(env))]),
        "finding true edge.yaml:12"
    );
    let first = pod(args).replace("containers:", "initContainers:");
    assert!(first.contains("initContainers:"), "{first}");
    assert_eq!(all(API, &[("edge.yaml", &first)]), [""; 0]);
    let from = format!(
        "{}          envFrom: [{{secretRef: {{name: a}}}}]\n",
        env.replace("INSECURE", "DASHBOARD")
    );
    unknown(&one(API, &[("edge.yaml", &pod(&from))]), "`envFrom`");
}

// ---- The certificates of the servers behind it ------------------------------------------------------------------

#[test]
fn a_certificate_left_unchecked_is_a_finding_wherever_traefik_has_the_setting() {
    for (text, is) in [
        (
            "http:\n  serversTransports:\n    shop:\n      insecureSkipVerify: true\n",
            "`http.serversTransports.shop` in the Traefik configuration in traefik/a.yml: finding true traefik/a.yml:4",
        ),
        (
            "tcp:\n  serversTransports:\n    shop:\n      tls:\n        insecureSkipVerify: true\n",
            "`tcp.serversTransports.shop.tls` in the Traefik configuration in traefik/a.yml: finding true traefik/a.yml:5",
        ),
        (
            "http:\n  middlewares:\n    who:\n      forwardAuth:\n        address: https://a\n        tls: {insecureSkipVerify: true}\n",
            "`http.middlewares.who.forwardAuth.tls` in the Traefik configuration in traefik/a.yml: finding true traefik/a.yml:6",
        ),
        (
            "entryPoints: {}\nserversTransport:\n  insecureSkipVerify: false\n",
            "`serversTransport` in the Traefik configuration in traefik/a.yml: credit false traefik/a.yml:3",
        ),
    ] {
        assert_eq!(all(CERTIFICATE, &[("traefik/a.yml", text)]), [is]);
    }
    // Traefik 1's own, for every server.
    let one_seven = "insecureSkipVerify = true\n[entryPoints.http]\naddress = \":80\"\n";
    assert_eq!(
        all(CERTIFICATE, &[("traefik.toml", one_seven)]),
        ["the Traefik configuration in traefik.toml: finding true traefik.toml:1"]
    );
}

#[test]
fn what_is_not_traefiks_own_check_of_a_certificate_is_not_judged_as_one() {
    // A plugin's settings are the plugin's, and nothing is said where nothing is written.
    let plugin = "http:\n  routers: {}\n  middlewares:\n    a:\n      plugin:\n        b:\n          insecureSkipVerify: true\n";
    assert_eq!(all(CERTIFICATE, &[("a.yml", plugin)]), [""; 0]);
    let none = "http:\n  serversTransports:\n    a:\n      serverName: b\n";
    assert_eq!(all(CERTIFICATE, &[("a.yml", none)]), [""; 0]);
    let spiffe = "http:\n  serversTransports:\n    a:\n      insecureSkipVerify: true\n      spiffe:\n        trustDomain: b\n";
    unknown(&one(CERTIFICATE, &[("a.yml", spiffe)]), "spiffe");
}

#[test]
fn flags_and_labels_leave_a_certificate_unchecked_only_where_traefik_reads_it_from_them() {
    let text = flags(
        "--serversTransport.insecureSkipVerify=true --http.serversTransports.a.insecureSkipVerify=true",
    );
    assert_eq!(
        all(CERTIFICATE, &[("compose.yml", &text)]),
        [
            "`serversTransport` in Traefik in compose service `edge` in compose.yml: finding true compose.yml:7"
        ]
    );
    let app = |labels: &str| {
        let text = format!("services:\n  app:\n    image: shop\n    {labels}\n");
        all(CERTIFICATE, &[("compose.yml", &text)])
    };
    let auth = "traefik.http.middlewares.who.forwardauth.tls.insecureSkipVerify";
    let is = [
        "`http.middlewares.who.forwardauth.tls` in the labels of compose service `app` in compose.yml: finding true compose.yml:4",
    ];
    assert_eq!(app(&format!("labels: [\"{auth}=true\"]")), is);
    assert_eq!(app(&format!("labels: {{{auth}: \"true\"}}")), is);
    assert_eq!(app(&format!("deploy: {{labels: [\"{auth}=true\"]}}")), is);
    // Traefik passes over a transport written in labels, and over a service it is told to leave alone.
    let transport = "traefik.http.serverstransports.a.insecureSkipVerify=true";
    assert_eq!(app(&format!("labels: [\"{transport}\"]")), [""; 0]);
    let off = format!("labels: [\"{auth}=true\", \"traefik.enable=false\"]");
    assert_eq!(app(&off), [""; 0]);
}

#[test]
fn traefiks_kinds_of_kubernetes_object_are_read_and_anothers_of_the_same_name_are_not() {
    let object = |group: &str, kind: &str, spec: &str| {
        format!(
            "apiVersion: {group}/v1alpha1\nkind: {kind}\nmetadata:\n  name: shop\nspec:\n{spec}"
        )
    };
    let skip = "  insecureSkipVerify: true\n";
    for (kind, spec, line) in [
        ("ServersTransport", skip, 6),
        (
            "ServersTransportTCP",
            "  tls:\n    insecureSkipVerify: true\n",
            7,
        ),
        (
            "Middleware",
            "  forwardAuth:\n    tls:\n      insecureSkipVerify: true\n",
            8,
        ),
    ] {
        for group in ["traefik.io", "traefik.containo.us"] {
            assert_eq!(
                all(CERTIFICATE, &[("a.yaml", &object(group, kind, spec))]),
                [format!(
                    "{kind} `shop` in a.yaml: finding true a.yaml:{line}"
                )]
            );
        }
        assert_eq!(
            all(
                CERTIFICATE,
                &[("a.yaml", &object("example.com", kind, spec))]
            ),
            [""; 0]
        );
    }
    // Kubernetes drops a name in other letters.
    let other = object(
        "traefik.io",
        "ServersTransport",
        "  insecureskipverify: true\n",
    );
    assert_eq!(all(CERTIFICATE, &[("a.yaml", &other)]), [""; 0]);
    let spiffe = object(
        "traefik.io",
        "ServersTransport",
        &format!("{skip}  spiffe:\n    trustDomain: a\n"),
    );
    unknown(&one(CERTIFICATE, &[("a.yaml", &spiffe)]), "spiffe");
    let old = object("traefik.io", "TLSOption", "  minVersion: VersionTLS11\n");
    assert_eq!(
        all(TLS, &[("a.yaml", &old)]),
        ["TLSOption `shop` in a.yaml: finding VersionTLS11 a.yaml:6"]
    );
    let bare = object("traefik.io", "TLSOption", "  sniStrict: true\n");
    unknown(&one(TLS, &[("a.yaml", &bare)]), "no image in this folder");
    let dockerfile = ("Dockerfile", "FROM traefik:v2.10\n");
    assert_eq!(
        one(TLS, &[("a.yaml", &bare), dockerfile]),
        "finding by traefik.tls_option_min_version-before-2.11"
    );
}

// ---- The versions of TLS ----------------------------------------------------------------------------------------

fn option(lowest: &str) -> String {
    format!("tls:\n  options:\n    default:\n      sniStrict: true\n{lowest}")
}

#[test]
fn a_tls_option_is_judged_by_the_lowest_version_it_names() {
    for (version, is) in [
        ("VersionTLS10", "finding VersionTLS10 traefik/a.yml:5"),
        ("VersionTLS11", "finding VersionTLS11 traefik/a.yml:5"),
        ("VersionTLS12", "credit VersionTLS12 traefik/a.yml:5"),
        ("VersionTLS13", "credit VersionTLS13 traefik/a.yml:5"),
    ] {
        let text = option(&format!("      minVersion: {version}\n"));
        assert_eq!(one(TLS, &[("traefik/a.yml", &text)]), is);
    }
    // Traefik passes over a spelling it does not know, and 2.10.7 then accepted TLS 1.0.
    for version in ["versiontls13", "TLS13", "\"1.3\""] {
        let text = option(&format!("      minVersion: {version}\n"));
        unknown(&one(TLS, &[("traefik/a.yml", &text)]), "does not know");
    }
    let filled = option("      minVersion: '{{ env \"A\" }}'\n");
    unknown(
        &one(TLS, &[("traefik/a.yml", &filled)]),
        "line 5 leaves its value",
    );
    // Traefik takes no option from a label.
    let label = "services:\n  a:\n    image: b\n    labels: [traefik.tls.options.a.minversion=VersionTLS10]\n";
    assert_eq!(all(TLS, &[("compose.yml", label)]), [""; 0]);
    // The lowest version Traefik uses as a client says nothing of what it serves.
    let client = "http:\n  serversTransports:\n    a:\n      minVersion: VersionTLS10\n";
    assert_eq!(all(TLS, &[("a.yml", client)]), [""; 0]);
}

#[test]
fn an_option_with_no_lowest_version_goes_by_the_version_of_traefik() {
    let with = |image: &str| {
        let image = format!("FROM {image}\n");
        one(
            TLS,
            &[("traefik/a.yml", &option("")), ("Dockerfile", &image)],
        )
    };
    let safe = "credit by traefik.tls_option_min_version";
    let old = "finding by traefik.tls_option_min_version-before-2.11";
    for (image, is) in [
        ("traefik:v3.8.3", safe),
        ("traefik:3", safe),
        ("traefik:v2.11", safe),
        ("traefik:v2.10.7", old),
        ("traefik:v2.8", old),
    ] {
        assert_eq!(with(image), is, "{image}");
    }
    // `v2` has been a release of each kind, and nothing is known of one that is not out.
    for image in [
        "traefik:v2",
        "traefik:v3.9",
        "traefik:v4",
        "traefik:latest",
        "traefik:1.7",
    ] {
        assert!(with(image).starts_with("unknown: "), "{image}");
    }
    let two = "FROM traefik:v3.8 AS a\nFROM traefik:v2.8\n";
    let said = one(TLS, &[("traefik/a.yml", &option("")), ("Dockerfile", two)]);
    unknown(&said, "more than one version");
}

/// What is said of sites that name no option, for a compose file with these flags and other files beside it.
fn no_option(more: &str, files: &[(&str, &str)]) -> Vec<String> {
    let text = flags(more);
    let mut all_files = vec![("compose.yml", text.as_str())];
    all_files.extend(files);
    all(TLS, &all_files)
}

const SECURE: &str = "--entrypoints.s.http.tls=true";

#[test]
fn sites_that_name_no_option_go_by_the_version_too_and_only_where_one_is_served_over_tls() {
    assert_eq!(no_option("--api.dashboard=true", &[]), [""; 0]);
    assert_eq!(no_option("--entrypoints.s.http.tls=false", &[]), [""; 0]);
    let name = "no TLS option named, in Traefik in compose service `edge` in compose.yml: ";
    for more in [
        SECURE,
        "--entrypoints.s.http.tls.certresolver=a",
        "--certificatesresolvers.a.acme.email=b",
    ] {
        assert_eq!(
            no_option(more, &[]),
            [format!("{name}credit by traefik.tls_min_version")],
            "{more}"
        );
    }
    let old = |version: &str| {
        let text = flags(SECURE).replace("traefik:v3.8", &format!("traefik:{version}"));
        one(TLS, &[("compose.yml", &text)])
    };
    assert_eq!(
        old("v2.8.8"),
        "finding by traefik.tls_min_version-before-2.9"
    );
    // 2.9 to 2.10 hold these sites to 1.2, and an option that names no version to nothing.
    assert_eq!(old("v2.10"), "credit by traefik.tls_min_version");
    unknown(&old("latest"), "names no version");
    let labels =
        "services:\n  app:\n    image: shop\n    labels: [\"traefik.http.routers.a.tls=true\"]\n";
    let said = all(
        TLS,
        &[("a/compose.yml", labels), ("compose.yml", &flags("--ping"))],
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].ends_with("credit by traefik.tls_min_version"),
        "{said:?}"
    );
}

#[test]
fn of_two_traefiks_each_is_judged_by_its_own_version() {
    let two = |first: &str, second: &str| {
        let text = format!(
            "services:\n  a:\n    image: traefik:v3.8\n    command: [\"--ping\"{first}]\n  b:\n    image: \
             traefik:v2.8\n    command: [\"--ping\"{second}]\n"
        );
        all(TLS, &[("compose.yml", &text)])
    };
    let name = |service: &str| {
        format!("no TLS option named, in Traefik in compose service `{service}` in compose.yml: ")
    };
    let new = format!("{}credit by traefik.tls_min_version", name("a"));
    let old = format!("{}finding by traefik.tls_min_version-before-2.9", name("b"));
    let on = format!(", \"{SECURE}\"");
    assert_eq!(two("", &on), std::slice::from_ref(&old));
    assert_eq!(two(&on, ""), std::slice::from_ref(&new));
    assert_eq!(two(&on, &on), [new.clone(), old.clone()]);
    // A label does not say which of them serves the site.
    let label = format!("{on}]\n    labels: [traefik.http.routers.a.tls=true");
    assert_eq!(two("", &label), [new, old]);
}

#[test]
fn an_option_named_default_is_what_those_sites_use() {
    let default = option("      minVersion: VersionTLS10\n");
    let said = no_option(
        &format!("{SECURE} --providers.file.filename=/etc/routes/a.yml"),
        &[("traefik/a.yml", &default)],
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("option `default`") && said[0].contains("finding"),
        "{said:?}"
    );
    let another = default.replace("default:", "shop:");
    let said = no_option(
        &format!("{SECURE} --providers.file.filename=/etc/routes/a.yml"),
        &[("traefik/a.yml", &another)],
    );
    assert_eq!(said.len(), 2, "{said:?}");
}

/// Built to look right: a new release and TLS, where what sets the lowest version is somewhere the folder does not hold.
#[test]
fn a_credit_for_a_version_left_out_is_not_given_where_it_could_be_set_out_of_sight() {
    let routes = (
        "routes/a.yml",
        "http:\n  routers:\n    a: {rule: x, service: y}\n",
    );
    let file = |place: &str| format!("{SECURE} --providers.file.{place}");
    for more in [
        file("filename=/etc/routes/other.yml"),
        file("directory=/etc/elsewhere"),
        file("directory=${ROUTES}"),
        format!("{SECURE} --providers.kubernetescrd"),
        format!("{SECURE} --providers.http.endpoint=http://a"),
        format!("{SECURE} --providers.redis.endpoints=a:6379"),
    ] {
        let said = no_option(&more, &[routes]);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(
            said[0].contains("unknown: ") && said[0].contains("compose.yml line 8"),
            "{more}: {said:?}"
        );
    }
    for more in [
        file("filename=/etc/routes/a.yml"),
        file("directory=/routes/"),
    ] {
        let said = no_option(&more, &[routes]);
        assert!(
            said[0].ends_with("credit by traefik.tls_min_version"),
            "{more}: {said:?}"
        );
        // The same, with a file beside it that could not be read, or one that is filled in.
        let said = no_option(
            &more,
            &[routes, ("routes/traefik.toml", "[tls.options.default\n")],
        );
        assert!(
            said[0].contains("routes/traefik.toml was not read"),
            "{more}: {said:?}"
        );
        let filled = "http:\n  routers:\n    a: {rule: x, service: '{{ env \"B\" }}'}\n";
        let said = no_option(&more, &[routes, ("routes/b.yml", filled)]);
        assert!(said[0].contains("routes/b.yml"), "{more}: {said:?}");
    }
    // Routes alone, with nothing that says what else Traefik reads.
    let tls = "http:\n  routers:\n    a: {rule: x, service: y, tls: {}}\n";
    let said = one(
        TLS,
        &[("a.yml", tls), ("Dockerfile", "FROM traefik:v3.8\n")],
    );
    unknown(&said, "what else Traefik reads");
    // Go's own switch for the old versions.
    let text = format!(
        "{}    environment: [GODEBUG=tls10server=1]\n",
        flags(SECURE)
    );
    unknown(&one(TLS, &[("compose.yml", &text)]), "GODEBUG");
}

// ---- Templates --------------------------------------------------------------------------------------------------

#[test]
fn what_a_template_decides_is_not_read_as_written() {
    let transport = "http:\n  serversTransports:\n    a:\n      insecureSkipVerify: true\n";
    // A comment in YAML is still an action to Traefik.
    let decided = format!("# {{{{ if env \"A\" }}}}\n{transport}# {{{{ end }}}}\n");
    unknown(&one(CERTIFICATE, &[("a.yml", &decided)]), "is a template");
    let decided = format!("# {{%- if a %}}\n{transport}# {{%- endif %}}\n");
    unknown(&one(CERTIFICATE, &[("a.yml", &decided)]), "is a template");
    // A value filled in elsewhere leaves what is written written, and takes a credit away.
    let elsewhere =
        format!("{transport}  middlewares:\n    b:\n      headers: {{c: '{{{{ env \"D\" }}}}'}}\n");
    assert_eq!(
        one(CERTIFICATE, &[("a.yml", &elsewhere)]),
        "finding true a.yml:4"
    );
    let safe = elsewhere.replace("Verify: true", "Verify: false");
    unknown(&one(CERTIFICATE, &[("a.yml", &safe)]), "a part of a.yml");
    let filled = transport.replace("true", "'{{ env \"A\" }}'");
    unknown(&one(CERTIFICATE, &[("a.yml", &filled)]), "a.yml line 4");
    let alias = format!("a: &a true\n{}", transport.replace("true", "*a"));
    unknown(&one(CERTIFICATE, &[("a.yml", &alias)]), "a.yml line 5");
    // Either can hold what is not seen to be set: a line more, or the dashboard's own setting.
    let comment = "# {{ env \"A\" }}\nproviders:\n  docker: {}\n";
    unknown(
        &one(API, &[("traefik.yml", comment)]),
        "a part of traefik.yml",
    );
    let alias = "a: &a\n  insecure: true\napi: *a\nproviders:\n  docker: {}\n";
    unknown(
        &one(API, &[("traefik.yml", alias)]),
        "a part of traefik.yml",
    );
}
