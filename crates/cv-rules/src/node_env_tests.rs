//! A container that may run the Express app, and whose image or environment the files do not hold, is said to be not
//! assessed, and never passed over (backlog 1048).

use crate::outcome::Outcome;
use crate::rules::NODE_ENV;
use crate::unit::Image;
use sv_frameworks::scratch::Scratch;

const EXPRESS: (&str, &str) = ("package.json", r#"{"dependencies":{"express":"^4.21.2"}}"#);

/// What the rule says: of what, and why it was not assessed (or `finding`, or `credit`).
fn said(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let root = Scratch::new("cv-node-env");
    for (path, text) in [EXPRESS].iter().chain(files) {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let table = crate::defaults::Table::load().expect("the table of defaults loads");
    crate::check(root.path(), &table)
        .assessed
        .into_iter()
        .filter(|a| a.rule_id == NODE_ENV.id)
        .map(|a| {
            let outcome = match a.outcome {
                Outcome::Unknown { why } => why,
                Outcome::SetSafe { .. } => "credit".to_owned(),
                _ => "finding".to_owned(),
            };
            (a.unit, outcome)
        })
        .collect()
}

/// A compose file with a service known to run Node.js, so that the report has an answer, and one more.
fn beside(service: &str) -> String {
    format!(
        "services:\n  web:\n    image: node:22\n    environment:\n      NODE_ENV: production\n  other:\n{service}"
    )
}

fn other(service: &str, more: &[(&str, &str)]) -> Option<String> {
    let compose = beside(service);
    let mut files = vec![("compose.yaml", compose.as_str())];
    files.extend(more);
    let said = said(&files);
    assert!(
        said.contains(&(
            "compose service `web` in compose.yaml".to_owned(),
            "credit".to_owned()
        )),
        "the setup: {said:?}"
    );
    said.into_iter()
        .find(|(unit, _)| unit.contains("`other`"))
        .map(|(_, why)| why)
}

#[test]
fn a_container_whose_image_a_variable_names_is_named() {
    for image in [
        "${IMAGE}",
        "$IMAGE",
        "${IMAGE:-node:22}",
        "${IMAGE:-postgres:16}",
        "${REGISTRY}/web:3",
        "registry:5000/${NAME}:3",
    ] {
        let why = other(&format!("    image: {image}\n"), &[]).expect(image);
        assert!(
            why.contains("which image it starts from") && why.contains('$'),
            "{image}: {why}"
        );
    }
    let why = other("    image: ${IMAGE:-node:22}\n", &[]).unwrap();
    assert!(why.contains("`${IMAGE:-node:22}`"), "{why}");
}

#[test]
fn a_node_image_whose_tag_a_variable_fills_in_is_the_node_image() {
    for image in ["node:${TAG}", "node:${TAG:-22}", "library/node:${TAG:-22}"] {
        let why = other(&format!("    image: {image}\n"), &[]).expect(image);
        assert!(why.contains("the node image's tag"), "{image}: {why}");
    }
}

#[test]
fn a_container_whose_environment_is_elsewhere_is_named() {
    for service in [
        "    image: acme/api:3\n    env_file: .env\n",
        "    image: api\n    env_file: .env\n",
    ] {
        let why = other(service, &[]).expect(service);
        assert!(why.contains("may be set in `.env`"), "{service}: {why}");
    }
    let why = other(
        "    image: acme/api:3\n    environment:\n      - ${NAME}=production\n",
        &[],
    )
    .unwrap();
    assert!(why.contains("${NAME}"), "{why}");
}

#[test]
fn a_build_cv_cannot_read_is_named() {
    let build = "    build: ./api\n";
    let why = other(build, &[]).unwrap();
    assert!(why.contains("which cv could not read"), "{why}");
    let base = other(
        build,
        &[("api/Dockerfile", "ARG BASE=node:22\nFROM ${BASE}\n")],
    )
    .unwrap();
    assert!(base.contains("`${BASE}`"), "{base}");
    // The same of a Dockerfile that no service builds.
    let alone = said(&[("Dockerfile", "ARG BASE=node:22\nFROM ${BASE}\n")]);
    assert!(
        alone.len() == 1
            && alone[0].0 == "the image built from Dockerfile"
            && alone[0].1.contains("`${BASE}`"),
        "{alone:?}"
    );
}

/// What a person runs beside the app is not the app, and a report that named each database would be read by nobody.
#[test]
fn another_program_s_container_stays_out() {
    for service in [
        "    image: postgres:16\n",
        "    image: postgres:${TAG:-16}\n    env_file: .env\n",
        "    image: bitnami/postgresql:16\n    env_file: .env\n",
        "    image: ghcr.io/acme/api:3\n",
        "    image: ghcr.io/acme/api:${TAG}\n    environment:\n      PORT: ${PORT}\n",
    ] {
        assert_eq!(other(service, &[]), None, "{service}");
    }
    let built = "    build: ./api\n    env_file: .env\n";
    assert_eq!(
        other(built, &[("api/Dockerfile", "FROM python:3.13\n")]),
        None
    );
}

#[test]
fn it_is_so_in_a_manifest_a_chart_and_a_terraform_file() {
    let pod = |name: &str, more: &str| {
        format!(
            "apiVersion: v1\nkind: Pod\nmetadata:\n  name: p\nspec:\n  {name}:\n    - name: api\n      image: {more}"
        )
    };
    let manifest = pod("containers", "acme/api:3\n      envFrom: []\n");
    let read = said(&[("k8s.yaml", &manifest)]);
    assert!(
        read.len() == 1 && read[0].1.contains("`envFrom`"),
        "{read:?}"
    );
    // An init container does not serve the app, so nothing is said of it but what is said of the folder.
    let init = said(&[("k8s.yaml", &pod("initContainers", "${IMAGE}\n"))]);
    assert!(
        init.len() == 1 && init[0].0 == "the Express app",
        "{init:?}"
    );
    let template = pod(
        "containers",
        "\"{{ .Values.image.repository }}:{{ .Values.image.tag }}\"\n",
    );
    let chart = said(&[
        (
            "chart/Chart.yaml",
            "apiVersion: v2\nname: c\nversion: 1.0.0\n",
        ),
        ("chart/templates/pod.yaml", &template),
    ]);
    assert!(
        chart.len() == 1 && chart[0].1.contains("`{{ .Values.image.repository }}`"),
        "{chart:?}"
    );
    let terraform = said(&[(
        "main.tf",
        "resource \"aws_ecs_task_definition\" \"web\" {\n  family = \"web\"\n  container_definitions = jsonencode([{\n    \
         name = \"api\"\n    image = \"${aws_ecr_repository.api.repository_url}:latest\"\n  }])\n}\n",
    )]);
    assert!(
        terraform.len() == 1 && terraform[0].1.contains("aws_ecr_repository.api"),
        "{terraform:?}"
    );
}

#[test]
fn a_colon_inside_a_variable_starts_no_tag() {
    let parts = |name: &str| {
        let image = Image::parse(name);
        (image.repository, image.tag)
    };
    let read =
        |repository: &str, tag: Option<&str>| (repository.to_owned(), tag.map(str::to_owned));
    assert_eq!(parts("node:${T:-22}"), read("node", Some("${T:-22}")));
    assert_eq!(parts("${I:-Node:22}"), read("${I:-Node:22}", None));
    assert_eq!(
        parts("${REG:-docker.io}/nginx:1.27"),
        read("${REG:-docker.io}/nginx", Some("1.27"))
    );
    assert_eq!(parts("host:5000/Web"), read("host:5000/web", None));
}

/// Express compares it to the letter: run with `Production`, it sends the stack trace (backlog 1057).
#[test]
fn production_in_other_letters_is_not_production() {
    for (value, is) in [
        ("production", "credit"),
        ("Production", "finding"),
        ("PRODUCTION", "finding"),
    ] {
        let compose = format!(
            "services:\n  web:\n    image: node:22\n    environment:\n      NODE_ENV: {value}\n"
        );
        let docker = format!("FROM node:22\nENV NODE_ENV={value}\n");
        for file in [
            ("compose.yaml", compose.as_str()),
            ("Dockerfile", docker.as_str()),
        ] {
            let said = said(&[file]);
            assert_eq!(said.len(), 1, "{said:?}");
            assert_eq!(said[0].1, is, "{value} in {}", file.0);
        }
    }
}
