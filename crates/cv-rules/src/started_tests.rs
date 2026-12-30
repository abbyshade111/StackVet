//! What a container starts can set `NODE_ENV` over everything else (backlog 1061).

use crate::outcome::Outcome;
use crate::rules::NODE_ENV;
use crate::unit::Layer;
use sv_frameworks::scratch::Scratch;

fn package(scripts: &str) -> String {
    format!("{{\n\"dependencies\":{{\"express\":\"^4.21.2\"}},\n\"scripts\":{{\n{scripts}}}}}")
}

/// What is said of each container: `finding` where nothing sets it, `?` and why where it is not known, and otherwise what it
/// is set to, with the file and line.
fn all(files: &[(&str, &str)]) -> Vec<String> {
    let root = Scratch::new("cv-started");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let table = crate::defaults::Table::load().expect("the table of defaults loads");
    let report = crate::check(root.path(), &table);
    let of_the_rule = report
        .assessed
        .into_iter()
        .filter(|a| a.rule_id == NODE_ENV.id);
    of_the_rule
        .map(|a| match a.outcome {
            Outcome::Unknown { why } => format!("? {why}"),
            Outcome::SetSafe { value, at } | Outcome::SetUnsafe { value, at } => {
                let script = at.layer == Layer::PackageJson;
                assert_eq!(script, at.file.ends_with("package.json"));
                format!("{value} {}:{}", at.file, at.line)
            }
            Outcome::MissingDefaultUnsafe { .. } => "finding".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

fn one(files: &[(&str, &str)]) -> String {
    let mut said = all(files);
    assert_eq!(said.len(), 1, "{said:?}");
    said.remove(0)
}

/// An image that ends in these lines, of an app with these scripts.
fn image(end: &str, scripts: &str) -> String {
    let dockerfile = format!("FROM node:22\n{end}\n");
    one(&[
        ("package.json", &package(scripts)),
        ("Dockerfile", &dockerfile),
    ])
}

fn each(cases: &[(&str, &str, &str)]) {
    for (end, scripts, expected) in cases {
        let said = image(end, scripts);
        let same = match *expected {
            "?" => {
                said.starts_with("? it is set in ")
                    || said.starts_with("? what starts it ")
                    || said.starts_with("? ") && said.contains("NODE_ENV")
            }
            other => said == other,
        };
        assert!(same, "{end} | {scripts}: {said}, and not {expected}");
    }
}

const SETS: &str = "\"start\": \"NODE_ENV=production node a.js\"";
const TEST: &str = "\"start\": \"node a.js\",\n\"test\": \"NODE_ENV=production jest\"";

#[test]
fn a_command_or_the_script_it_runs_sets_it() {
    each(&[
        (
            "CMD NODE_ENV=production node a.js",
            "",
            "production Dockerfile:2",
        ),
        (
            "CMD NODE_ENV=development node a.js",
            "",
            "development Dockerfile:2",
        ),
        (
            "CMD NODE_ENV='production' node a.js",
            "",
            "production Dockerfile:2",
        ),
        (
            "CMD [\"sh\", \"-c\", \"NODE_ENV=production node a.js\"]",
            "",
            "production Dockerfile:2",
        ),
        (
            "CMD [\"env\", \"NODE_ENV=production\", \"node\", \"a.js\"]",
            "",
            "production Dockerfile:2",
        ),
        (
            "CMD [\"npx\", \"-y\", \"cross-env\", \"NODE_ENV=production\", \"tsx\", \"a.ts\"]",
            "",
            "production Dockerfile:2",
        ),
        (
            "ENTRYPOINT [\"tini\", \"--\"]\nCMD NODE_ENV=production exec node a.js",
            "",
            "production Dockerfile:3",
        ),
        (
            "ENTRYPOINT [\"env\", \"NODE_ENV=production\"]\nCMD [\"node\", \"a.js\"]",
            "",
            "production Dockerfile:2",
        ),
        ("CMD npm start", SETS, "production package.json:4"),
        (
            "CMD [\"npm\", \"--silent\", \"run\", \"start\"]",
            SETS,
            "production package.json:4",
        ),
        (
            "ENTRYPOINT [\"npm\"]\nCMD [\"start\", \"--\", \"--port\", \"80\"]",
            SETS,
            "production package.json:4",
        ),
        ("CMD yarn start", SETS, "production package.json:4"),
        ("CMD node --run start", SETS, "production package.json:4"),
        ("CMD node --run=start", SETS, "production package.json:4"),
        (
            "CMD npm start",
            "\"start\": \"npm run go\",\n\"go\": \"cross-env NODE_ENV=production node a.js\"",
            "production package.json:5",
        ),
        // A command in the stage before its entry point is kept, and each part has its own line.
        (
            "CMD [\"node\", \"a.js\"]\nENTRYPOINT [\"env\", \"NODE_ENV=production\"]",
            "",
            "production Dockerfile:3",
        ),
        // What is in quotes is one command's.
        (
            "CMD NODE_ENV=production sh -c 'true; node a.js'",
            "",
            "production Dockerfile:2",
        ),
        // What is nearer the app wins.
        (
            "CMD NODE_ENV=production npm start",
            "\"start\": \"NODE_ENV=test node a.js\"",
            "test package.json:4",
        ),
        (
            "CMD NODE_ENV=production npm start",
            "\"start\": \"node a.js\"",
            "production Dockerfile:2",
        ),
        (
            "CMD NODE_ENV=production sh -c 'node a.js'",
            "",
            "production Dockerfile:2",
        ),
        (
            "CMD NODE_ENV=production NODE_ENV=test node a.js",
            "",
            "test Dockerfile:2",
        ),
        // It is over what the image sets, either way.
        (
            "ENV NODE_ENV=production\nCMD npm start",
            "\"start\": \"NODE_ENV=development node a.js\"",
            "development package.json:4",
        ),
        (
            "ENV NODE_ENV=development\nCMD npm start",
            SETS,
            "production package.json:4",
        ),
        (
            "ENV NODE_ENV=production\nCMD npm start",
            "\"start\": \"node a.js\"",
            "production Dockerfile:2",
        ),
    ]);
}

#[test]
fn the_line_is_the_script_s_and_not_another_use_of_its_name() {
    let app = "{\"dependencies\":{\"express\":\"^4.21.2\"},\n\"config\":{\"start\":\"1\"},\n\"scripts\":{\n\"start\":\"NODE_ENV=production node a.js\"}}";
    let docker = "FROM node:22\nCMD npm start\n";
    let said = one(&[("package.json", app), ("Dockerfile", docker)]);
    assert_eq!(said, "production package.json:4");
}

/// Each looks as if it set `production` for the app, and does not.
#[test]
fn what_the_container_does_not_run_gives_no_credit_and_hides_nothing() {
    each(&[
        ("CMD npm start", TEST, "finding"),
        ("CMD node a.js", SETS, "finding"),
        (
            "CMD npm start",
            "\"prestart\": \"export NODE_ENV=production\",\n\"start\": \"node a.js\"",
            "finding",
        ),
        (
            "CMD NODE_ENV=production node a.js\nCMD node a.js",
            "",
            "finding",
        ),
        (
            "CMD NODE_ENV=production node a.js\nENTRYPOINT node a.js",
            "",
            "finding",
        ),
        (
            "ENTRYPOINT node a.js\nCMD NODE_ENV=production node a.js",
            "",
            "finding",
        ),
        (
            "RUN NODE_ENV=production npm start\nCMD node a.js",
            SETS,
            "finding",
        ),
        (
            "HEALTHCHECK CMD NODE_ENV=production node a.js\nCMD node a.js",
            "",
            "finding",
        ),
        (
            "# CMD NODE_ENV=production node a.js\nCMD node a.js",
            "",
            "finding",
        ),
        ("CMD OTHER=production node a.js", "", "finding"),
        // An `npm start` with no script of that name runs `server.js`.
        (
            "CMD npm start",
            "\"test\": \"NODE_ENV=production jest\"",
            "finding",
        ),
        ("CMD npx tsx a.ts", SETS, "finding"),
        ("CMD ./wait.sh db -- node a.js", SETS, "finding"),
        ("CMD npm run build && npm start", TEST, "finding"),
    ]);
    // A stage that names an entry point is not given the command of the one it is built from.
    let stages = "FROM node:22 AS base\nCMD NODE_ENV=production node a.js\nFROM base\nENTRYPOINT [\"node\", \"a.js\"]\n";
    let files = [
        ("package.json", package("")),
        ("Dockerfile", stages.to_owned()),
    ];
    let files = files.each_ref().map(|(a, b)| (*a, b.as_str()));
    assert_eq!(one(&files), "finding");
    // Where it names none, it is.
    let kept = stages.replace("ENTRYPOINT [\"node\", \"a.js\"]", "RUN true");
    assert_eq!(
        one(&[files[0], ("Dockerfile", &kept)]),
        "production Dockerfile:2"
    );
}

#[test]
fn what_cannot_be_followed_is_not_known() {
    each(&[
        (
            "CMD npm run migrate && NODE_ENV=production node a.js",
            "",
            "?",
        ),
        (
            "CMD NODE_ENV=production npm run migrate; node a.js",
            "",
            "?",
        ),
        ("CMD export NODE_ENV=production; node a.js", "", "?"),
        ("CMD npm run build && npm start", SETS, "?"),
        ("CMD NODE_ENV=$MODE node a.js", "", "?"),
        ("CMD NODE_ENV=production pm2-runtime a.config.js", "", "?"),
        ("CMD NODE_ENV=production", "", "?"),
        ("CMD [\"NODE_ENV=production\", \"node\", \"a.js\"]", "", "?"),
        (
            "CMD npm ci",
            "\"ci\": \"NODE_ENV=production node a.js\"",
            "?",
        ),
        ("CMD env -u NODE_ENV node a.js", "", "?"),
        // Each clears what the image sets, or can, and does not name it.
        ("ENV NODE_ENV=production\nCMD env -i node a.js", "", "?"),
        (
            "ENV NODE_ENV=production\nCMD sudo -u node node a.js",
            "",
            "?",
        ),
        (
            "ENV NODE_ENV=production\nCMD pm2-runtime start ecosystem.config.js",
            "",
            "?",
        ),
        ("ENV NODE_ENV=production\nCMD pm2-runtime app.json", "", "?"),
        ("CMD pm2-runtime a.js --env production", "", "?"),
        ("CMD pm2-runtime a.js", "", "finding"),
        ("CMD NODE_ENV=production env -i node a.js", "", "?"),
        ("CMD NODE_ENV=production bash ./start.sh", "", "?"),
        ("CMD node a.js --define NODE_ENV=production", "", "?"),
        ("CMD ./wait.sh db -- npm start", SETS, "?"),
        (
            "CMD npx concurrently 'npm start' 'npm run other'",
            SETS,
            "?",
        ),
        ("CMD npm start --prefix server", SETS, "?"),
        ("CMD npm --prefix server start", SETS, "?"),
        // npm sets it itself when it is told to leave out the packages for development.
        ("CMD npm start --omit=dev", "\"start\": \"node a.js\"", "?"),
        (
            "CMD npm run start --production",
            "\"start\": \"NODE_ENV=test node a.js\"",
            "?",
        ),
        (
            "ENV NPM_CONFIG_OMIT=dev\nCMD npm start",
            "\"start\": \"node a.js\"",
            "?",
        ),
        ("ENV NPM_CONFIG_OMIT=dev\nCMD node a.js", "", "finding"),
        ("CMD npm_config_production=true npx tsx a.ts", "", "?"),
        // Two that start each other are not followed for ever.
        (
            "CMD npm start",
            "\"start\": \"npm run go\",\n\"go\": \"npm start\"",
            "?",
        ),
    ]);
}

#[test]
fn many_scripts_that_each_start_two_are_read_in_no_time() {
    use std::fmt::Write as _;
    let mut scripts = String::from("\"start\": \"npm run s0\"");
    for i in 0..60 {
        let next = i + 1;
        write!(scripts, ",\n\"s{i}\": \"npm run s{next}; npm run s{next}\"").unwrap();
    }
    let said = image("CMD npm start", &scripts);
    assert!(said.starts_with("? what starts it"), "{said}");
}

#[test]
fn a_container_s_own_command_is_over_its_image_s() {
    let app = package("\"start\": \"node a.js\",\n\"prod\": \"NODE_ENV=production node a.js\"");
    let of = |dockerfile: &str, service: &str| {
        let compose = format!("services:\n  web:\n    build: .\n{service}");
        one(&[
            ("package.json", &app),
            ("Dockerfile", dockerfile),
            ("compose.yaml", &compose),
        ])
    };
    let plain = "FROM node:22\nCMD npm start\n";
    let set = "FROM node:22\nCMD npm run prod\n";
    assert_eq!(of(plain, ""), "finding");
    assert_eq!(of(set, ""), "production package.json:5");
    assert_eq!(
        of(plain, "    command: npm run prod\n"),
        "production package.json:5"
    );
    assert_eq!(of(set, "    command: npm start\n"), "finding");
    assert_eq!(of(set, "    command: [npm, start]\n"), "finding");
    // One that names its own entry point is not given its image's command.
    assert_eq!(of(set, "    entrypoint: [node, a.js]\n"), "finding");
    assert_eq!(of(set, "    entrypoint: []\n"), "finding");
    let own = "    entrypoint: [env, NODE_ENV=production]\n    command: node a.js\n";
    assert_eq!(of(plain, own), "production compose.yaml:4");
    // Over what compose sets, and over a file cv does not read.
    let env = "    environment:\n      NODE_ENV: production\n";
    assert_eq!(of(plain, env), "production compose.yaml:5");
    let own = format!("{env}    command: env NODE_ENV=test node a.js\n");
    assert_eq!(of(plain, &own), "test compose.yaml:6");
    assert_eq!(of(set, "    env_file: .env\n"), "production package.json:5");
    // What has npm set it can be compose's.
    let omit = "    environment:\n      NPM_CONFIG_OMIT: dev\n";
    assert!(of(plain, omit).contains("npm sets NODE_ENV itself"));
}

#[test]
fn kubernetes_and_ecs_name_the_two_their_own_way() {
    let app = package("\"prod\": \"NODE_ENV=production node a.js\"");
    let pod = |container: &str| {
        let manifest = format!(
            "apiVersion: v1\nkind: Pod\nmetadata:\n  name: web\nspec:\n  containers:\n    - name: web\n      image: node:22\n{container}"
        );
        one(&[("package.json", &app), ("pod.yaml", &manifest)])
    };
    assert_eq!(pod(""), "finding");
    assert_eq!(
        pod("      command: [npm]\n      args: [run, prod]\n"),
        "production package.json:4"
    );
    let task = |container: &str| {
        let source = format!(
            "resource \"aws_ecs_task_definition\" \"t\" {{\n  family = \"t\"\n  container_definitions = jsonencode([{{\n    name = \"web\"\n    image = \"node:22\"\n{container}  }}])\n}}\n"
        );
        one(&[("package.json", &app), ("main.tf", &source)])
    };
    assert_eq!(task(""), "finding");
    assert_eq!(
        task("    entryPoint = [\"npm\"]\n    command = [\"run\", \"prod\"]\n"),
        "production package.json:4"
    );
}

#[test]
fn the_script_is_the_one_of_the_app_the_image_is_built_from() {
    let sets = package(SETS);
    let plain = package("\"start\": \"node a.js\"");
    let docker = ("web/Dockerfile", "FROM node:22\nCMD npm start\n");
    let of =
        |web: &str, api: &str| one(&[("web/package.json", web), ("api/package.json", api), docker]);
    assert_eq!(of(&sets, &plain), "production web/package.json:4");
    assert_eq!(of(&plain, &sets), "finding");
    // Two in what it is built from, that differ: which one it runs is not known.
    let both = |a: &str, b: &str| {
        one(&[
            ("package.json", a),
            ("api/package.json", b),
            ("Dockerfile", docker.1),
        ])
    };
    assert!(both(&sets, &plain).contains("more than one package.json"));
    assert_eq!(both(&sets, &sets), "production package.json:4");
    assert_eq!(both(&plain, &plain), "finding");
    // An image from elsewhere has a package.json of its own, which is not here.
    let compose = "services:\n  web:\n    image: ghcr.io/a/b:1\n    command: npm start\n    environment:\n      NODE_ENV: production\n";
    let other = package("\"start\": \"NODE_ENV=test node a.js\"");
    assert_eq!(
        one(&[("package.json", &other), ("compose.yaml", compose)]),
        "production compose.yaml:6"
    );
}

/// What is said to be read past, in every file.
fn past(files: &[(&str, &str)]) -> Vec<String> {
    let root = Scratch::new("cv-started-past");
    for (path, text) in files {
        std::fs::write(root.path().join(path), text).unwrap();
    }
    let table = crate::defaults::Table::load().expect("the table of defaults loads");
    let past = crate::check(root.path(), &table).read_past;
    past.iter()
        .map(|p| format!("{} {}", p.file, p.settings.join(" ")))
        .collect()
}

#[test]
fn what_was_read_of_a_start_is_not_said_to_be_read_past_and_another_container_s_is() {
    let app = package("");
    let compose = "services:\n  web:\n    build: .\n    command: node a.js\n    restart: always\n  db:\n    image: postgres:17\n    command: -c a=b\n";
    let pod = "apiVersion: v1\nkind: Pod\nmetadata:\n  name: web\nspec:\n  containers:\n    - name: web\n      image: node:22\n      command: [node]\n      args: [a.js]\n      tty: true\n";
    let docker = "FROM node:22\nENTRYPOINT [\"tini\"]\nEXPOSE 80\nCMD node a.js\n";
    let files = [
        ("Dockerfile", docker),
        ("compose.yaml", compose),
        ("pod.yaml", pod),
        ("package.json", app.as_str()),
    ];
    let mut said = past(&files);
    said.sort();
    assert_eq!(
        said,
        [
            "Dockerfile EXPOSE",
            "compose.yaml command",
            "compose.yaml restart",
            "pod.yaml tty"
        ]
    );
    // An app with no Express is not asked, so its start is read past.
    let mut said = past(&files[..3]);
    said.sort();
    assert!(said[0].contains("ENTRYPOINT EXPOSE CMD"), "{said:?}");
    assert!(said[2].contains("command restart"), "{said:?}");
}
