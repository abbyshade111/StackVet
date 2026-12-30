use super::*;

#[test]
fn both_words_are_known_in_every_form_a_builder_or_a_tool_takes() {
    for name in [
        "Dockerfile",
        "dockerfile",
        "Dockerfile.prod",
        "api.Dockerfile",
        "web.dockerfile",
        "Containerfile",
        "containerfile",
        "Containerfile.prod",
        "Containerfile.in",
        "api.Containerfile",
        "web.containerfile",
    ] {
        assert!(is_dockerfile(name), "{name}");
        assert!(is_one(name, ""), "{name}, whatever it holds");
    }
}

#[test]
fn a_name_that_only_looks_alike_is_none() {
    for name in [
        "Dockerfile.dockerignore",
        "api.Dockerfile.dockerignore",
        "Containerfile.containerignore",
        ".dockerignore",
        "MyDockerfile",
        "Dockerfiles",
        "containerfiles.md",
        "dockerfile_parser.py",
        "Dockerfile-notes.md",
    ] {
        assert!(!is_dockerfile(name), "{name}");
        assert!(!is_one(name, "FROM ubuntu\n"), "{name}");
    }
}

#[test]
fn a_dash_or_an_underscore_leaves_it_to_what_the_file_holds() {
    for name in ["Dockerfile-dev", "Dockerfile_dev", "Containerfile-dev"] {
        assert!(!is_dockerfile(name) && may_be_dockerfile(name), "{name}");
        assert!(is_one(name, "# syntax=x\n  from ubuntu:24.04\n"), "{name}");
        for script in ["#!/bin/sh\necho FROM ubuntu\n", "FROM\n", "# FROM x\n", ""] {
            assert!(!is_one(name, script), "{name}: {script}");
        }
    }
}
