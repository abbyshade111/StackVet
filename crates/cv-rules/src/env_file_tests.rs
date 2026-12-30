//! A container whose app reads a `.env` file is a finding only where the files show that none is there (backlog 1058).

use crate::outcome::Outcome;
use crate::rules::NODE_ENV;
use sv_frameworks::scratch::Scratch;

const DOTENV: &str = r#"{"dependencies":{"express":"^4.21.2","dotenv":"^17.0.0"}}"#;
const WHOLE: &str = "FROM node:22\nWORKDIR /app\nCOPY . .\nCMD node app.js\n";

fn all(files: &[(&str, &str)]) -> Vec<String> {
    let root = Scratch::new("cv-env-file");
    for (path, text) in files {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let table = crate::defaults::Table::load().expect("the table of defaults loads");
    crate::check(root.path(), &table)
        .assessed
        .into_iter()
        .filter(|a| a.rule_id == NODE_ENV.id)
        .map(|a| match a.outcome {
            Outcome::Unknown { why } => why,
            Outcome::SetSafe { .. } => "credit".to_owned(),
            Outcome::MissingDefaultUnsafe { .. } => "finding".to_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// What is said of the one container of an app with `dotenv`.
fn one(files: &[(&str, &str)]) -> String {
    let mut whole = vec![("package.json", DOTENV)];
    whole.extend(files);
    let mut said = all(&whole);
    assert_eq!(said.len(), 1, "{said:?}");
    said.remove(0)
}

fn image(dockerfile: &str, more: &[(&str, &str)]) -> String {
    let mut files = vec![("Dockerfile", dockerfile)];
    files.extend(more);
    one(&files)
}

/// Not assessed, for what this line of the Dockerfile can put in the image.
fn may(said: &str, line: usize) {
    let by = format!("Dockerfile line {line} can put one in the image");
    assert!(said.contains(&by), "{by}: {said}");
}

#[test]
fn an_app_that_reads_a_file_is_not_a_finding_where_one_can_be_copied_in() {
    may(&image(WHOLE, &[]), 3);
    // Nothing reads one, so none matters.
    let express = r#"{"dependencies":{"express":"^4.21.2"}}"#;
    assert_eq!(
        all(&[("package.json", express), ("Dockerfile", WHOLE)]),
        ["finding"]
    );
    // Where the default is not known, that is what is said.
    assert!(image(&WHOLE.replace("node:22", "node"), &[]).contains("the node image's tag"));
    // One that is set is set, whatever a file says.
    let set = WHOLE.replace("WORKDIR", "ENV NODE_ENV=production\nWORKDIR");
    assert_eq!(image(&set, &[]), "credit");
    let set = set.replace("production", "development");
    assert!(image(&set, &[]).contains("SetUnsafe"));
}

#[test]
fn what_has_a_file_read_can_be_a_script_or_the_command() {
    let express = r#"{"dependencies":{"express":"^4.21.2"}}"#;
    let with = |package: &str, dockerfile: &str| {
        let said = all(&[("package.json", package), ("Dockerfile", dockerfile)]);
        assert_eq!(said.len(), 1, "{said:?}");
        said[0].clone()
    };
    let script =
        r#"{"dependencies":{"express":"4"},"scripts":{"start":"node --env-file=.env a.js"}}"#;
    may(&with(script, WHOLE), 3);
    for command in [
        "CMD node --env-file=.env app.js",
        "CMD [\"node\", \"-r\", \"dotenv/config\", \"app.js\"]",
        "ENTRYPOINT [\"npx\", \"env-cmd\", \"node\", \"app.js\"]",
    ] {
        may(
            &with(express, &WHOLE.replace("CMD node app.js", command)),
            3,
        );
    }
    let compose =
        "services:\n  web:\n    build: .\n    command: [node, --env-file-if-exists=.env, app.js]\n";
    let said = all(&[
        ("package.json", express),
        ("Dockerfile", WHOLE),
        ("compose.yml", compose),
    ]);
    assert_eq!(said.len(), 1, "{said:?}");
    may(&said[0], 3);
}

#[test]
fn a_dockerignore_that_leaves_it_out_keeps_the_finding() {
    for out in [
        ".env",
        "/.env",
        "./.env  ",
        "node_modules\n.env*",
        "**/.env",
        "**/.env*",
        "*.env",
        ".e?v",
        "**",
        "*\n!package.json\n!src",
        "!.env\n.env",
        "\u{feff}.env",
        "\\.env",
    ] {
        assert_eq!(
            image(WHOLE, &[(".dockerignore", out)]),
            "finding",
            "{out:?}"
        );
    }
    for kept in [
        "",
        "node_modules",
        "# .env",
        ".env.local",
        "env",
        ".env/x",
        "*/.env",
        ".env\n!.env",
        "*\n!.env*",
        ".*\n!.[e]nv",
        ".[e]nv",
        "**\n!**/.env",
        "src/.env",
    ] {
        may(&image(WHOLE, &[(".dockerignore", kept)]), 3);
    }
}

#[test]
fn a_copy_that_does_not_take_it_in_keeps_the_finding() {
    let copies = |lines: &str| {
        let text = WHOLE.replace("COPY . .", lines);
        image(&text, &[("src/a.js", ""), ("config/b.js", "")])
    };
    for none in [
        "COPY package.json app.js ./",
        "COPY package*.json ./\nCOPY src ./src",
        "COPY --chown=node:node [\"package.json\", \"src/a.js\", \"./\"]",
        "COPY .env.example ./",
        "ADD https://example.com/app.tar.gz ./",
        "RUN node -e 'process.env.A'",
        "RUN node -p process.env",
        "ADD https://example.com/$APP.tar.gz ./",
        "ADD git@example.com:shop/$APP.git ./",
        // It keeps the folder it is in.
        "COPY --parents src ./",
        "RUN cat .env.example .envrc",
        "COPY <<TEXT ./a.txt",
    ] {
        assert_eq!(copies(none), "finding", "{none}");
    }
    for takes in [
        "COPY ./ /app",
        "COPY / /app/",
        "COPY . /srv",
        "COPY * ./",
        "COPY .env* ./",
        "COPY .env ./",
        "COPY .env.production .env",
        "COPY --chown=node . .",
        "COPY --parents . /srv",
        "COPY [\".\", \".\"]",
        "copy . .",
        "ADD . .",
        "COPY $FROM ./",
        // What is in the folder lands beside the app.
        "COPY src/ ./",
        "COPY s* ./",
        "COPY s[r]c ./",
        "COPY config/../src ./",
        "RUN cp .env.example .env",
        "RUN echo NODE_ENV=production>.env",
        "RUN echo \"NODE_ENV=production\" > /app/.env",
        "COPY <<TEXT ./.env",
        "COPY package.json \\\n  . ./",
    ] {
        may(&copies(takes), 3);
    }
}

#[test]
fn it_is_followed_from_one_stage_to_the_next() {
    let stages = |last: &str| {
        let text = format!(
            "FROM node:22 AS build\nWORKDIR /src\nCOPY . .\nRUN npm run build\nFROM node:22\nWORKDIR /app\n{last}\n"
        );
        image(&text, &[])
    };
    for none in [
        "COPY --from=build /src/dist ./dist",
        "COPY --from=build /src/package.json /src/node_modules ./",
        "COPY --from=0 /src/dist/ ./",
        "COPY --from=BUILD /src/dist ./",
        "COPY --from=nginx:1.29 /etc/nginx ./",
        "COPY --from=ghcr.io/astral-sh/uv:0.9 /uv /bin/",
    ] {
        assert_eq!(stages(none), "finding", "{none}");
    }
    for takes in [
        "COPY --from=build /src ./",
        "COPY --from=BUILD /src/ /app/",
        "COPY --from=0 src .",
        "COPY --from=build / /",
        "COPY --from=build /src/.env* ./",
        "COPY --from=build $SRC ./",
        "COPY --from=ghcr.io/shop/app:1 /app ./",
        "COPY --from=other /app /",
    ] {
        may(&stages(takes), 7);
    }
    // A file given that name in one stage has it in the next.
    let text = "FROM node:22 AS a\nCOPY prod.txt /src/.env\nFROM node:22\nWORKDIR /app\nCOPY --from=a /src/.env/ ./\n";
    may(&image(text, &[]), 5);
    // A stage made from another has what that one has.
    let text = "FROM node:22 AS base\nWORKDIR /app\nCOPY . .\nFROM base\nCMD node app.js\n";
    may(&image(text, &[]), 3);
    let text = "FROM node:22 AS base\nWORKDIR /app\nCOPY src ./\nFROM base AS next\nFROM next\n";
    may(&image(text, &[("src/a.js", "")]), 3);
}

#[test]
fn what_is_below_the_app_counts_only_where_the_app_starts() {
    let text = "FROM node:22\nWORKDIR /app\nCOPY src /app/src\nWORKDIR src\n";
    may(&image(text, &[("src/a.js", "")]), 3);
    let text = "FROM node:22\nWORKDIR /app\nCOPY src /app/src\n";
    assert_eq!(image(text, &[("src/a.js", "")]), "finding");
    // The app starts in a folder that came with the whole of it.
    let text = "FROM node:22\nCOPY . /srv\nWORKDIR /srv/src\n";
    let said = |ignore: &str| image(text, &[("src/a.js", ""), (".dockerignore", ignore)]);
    may(&said(".env"), 2);
    assert_eq!(said("**/.env"), "finding");
    // Below the folder it is built from, the app's own counts wherever it is put.
    let files = |ignore: &str| {
        let said = all(&[
            ("package.json", r#"{"workspaces":["server"]}"#),
            ("server/package.json", DOTENV),
            ("Dockerfile", "FROM node:22\nCOPY . /srv\n"),
            (".dockerignore", ignore),
        ]);
        assert_eq!(said.len(), 1, "{said:?}");
        said[0].clone()
    };
    may(&files(".env"), 2);
    assert_eq!(files(".env\nserver/.env"), "finding");
    assert_eq!(files(".env\nserver"), "finding");
    // Neither `*` nor `?` stands for a `/`.
    may(&files("*.env"), 2);
    may(&files(".env\nserver?.env"), 2);
    assert_eq!(files("**/.env"), "finding");
}

#[test]
fn the_ignore_file_that_counts_is_the_one_docker_reads() {
    let compose = |context: &str, file: &str| {
        format!(
            "services:\n  web:\n    build:\n      context: {context}\n      dockerfile: {file}\n"
        )
    };
    let said = |compose: &str, more: &[(&str, &str)]| {
        let mut files = vec![("compose.yml", compose), ("server/package.json", DOTENV)];
        files.extend(more);
        let said = all(&files);
        assert_eq!(said.len(), 1, "{said:?}");
        said[0].clone()
    };
    let below = compose("./server", "Dockerfile");
    let dockerfile = ("server/Dockerfile", WHOLE);
    let own = ("server/.dockerignore", ".env");
    assert_eq!(said(&below, &[dockerfile, own]), "finding");
    // One above the folder it is built from says nothing of it.
    let above = said(&below, &[dockerfile, (".dockerignore", "**/.env")]);
    assert!(above.contains("server/Dockerfile line 3"), "{above}");
    // Built from above, the one beside the Dockerfile says nothing.
    let whole = compose(".", "server/Dockerfile");
    let beside = said(&whole, &[dockerfile, own]);
    assert!(beside.contains("server/Dockerfile line 3"), "{beside}");
    assert_eq!(
        said(&whole, &[dockerfile, (".dockerignore", "**/.env")]),
        "finding"
    );
    // One named for the Dockerfile counts in place of the folder's.
    let named = ("server/Dockerfile.dockerignore", "node_modules");
    let instead = said(&whole, &[dockerfile, (".dockerignore", "**/.env"), named]);
    assert!(instead.contains("server/Dockerfile line 3"), "{instead}");
    let named = ("server/Dockerfile.dockerignore", "**/.env");
    assert_eq!(said(&whole, &[dockerfile, named]), "finding");
}

#[test]
fn a_dockerfile_built_by_itself_is_asked_of_each_folder_it_could_be_built_from() {
    let docker = ("docker/Dockerfile", WHOLE);
    assert_eq!(one(&[docker, (".dockerignore", ".env")]), "finding");
    let said = one(&[docker]);
    assert!(said.contains("docker/Dockerfile line 3"), "{said}");
    // In the app's own folder, it can be built from there, where the one above says nothing.
    let said = all(&[
        ("server/package.json", DOTENV),
        ("server/Dockerfile", WHOLE),
        (".dockerignore", "**/.env"),
    ]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("server/Dockerfile line 3"), "{said:?}");
}

#[test]
fn what_is_mounted_can_hold_one() {
    let compose = |more: &str| format!("services:\n  web:\n    build: .\n{more}");
    let left_out = (".dockerignore", ".env");
    let said = |more: &str| {
        one(&[
            ("Dockerfile", WHOLE),
            left_out,
            ("compose.yml", &compose(more)),
        ])
    };
    assert_eq!(said(""), "finding");
    for none in [
        "    volumes: [\"uploads:/app/uploads\"]\n",
        "    volumes: [\"/app/node_modules\"]\n",
        "    secrets: [db]\n",
        "    volumes: [\".:/application\"]\n",
    ] {
        assert_eq!(said(none), "finding", "{none}");
    }
    for holds in [
        "    volumes: [\".:/app\"]\n",
        "    volumes: [\"./:/app/:ro\"]\n",
        "    volumes:\n      - type: bind\n        source: .\n        target: /app\n",
        "    volumes: [\"./prod.env:/app/.env:ro\"]\n",
        "    volumes: [\"data:$WHERE\"]\n",
        "    configs:\n      - source: a\n        target: /app/.env\n",
        "    working_dir: /srv/web\n    volumes: [\".:/srv\"]\n",
    ] {
        assert!(
            said(holds).contains("mounted at"),
            "{holds}: {}",
            said(holds)
        );
    }
    // With no image of its own, what is mounted is all there is.
    let bare =
        "services:\n  web:\n    image: node:22\n    working_dir: /app\n    command: node app.js\n";
    assert_eq!(one(&[("compose.yml", bare)]), "finding");
    let mounted = format!("{bare}    volumes: [\".:/app\"]\n");
    assert!(one(&[("compose.yml", &mounted)]).contains("mounted at `/app`"));
    let pod = |at: &str| {
        let pod = format!(
            "apiVersion: v1\nkind: Pod\nmetadata: {{name: web}}\nspec:\n  containers:\n    - name: web\n      image: \
             node:22\n      workingDir: /app\n      volumeMounts:\n        - {{name: a, mountPath: {at}}}\n"
        );
        one(&[("pod.yaml", &pod)])
    };
    assert_eq!(pod("/data"), "finding");
    assert!(pod("/app/.env").contains("mounted at `/app/.env`"));
    let task = |at: &str| {
        let task = format!(
            "resource \"aws_ecs_task_definition\" \"web\" {{\n  family = \"web\"\n  container_definitions = \
             jsonencode([{{\n    name = \"web\"\n    image = \"node:22\"\n    workingDirectory = \"/app\"\n    \
             mountPoints = [{{ sourceVolume = \"a\", containerPath = \"{at}\" }}]\n  }}])\n}}\n"
        );
        one(&[("main.tf", &task)])
    };
    assert_eq!(task("/data"), "finding");
    assert!(task("/app").contains("mounted at `/app`"));
}
