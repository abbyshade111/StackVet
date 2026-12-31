//! Package files of kinds `sv` reads nothing of, named so that a list of packages is not called whole beside one
//! (backlog 1072; ADR-037). Each was found missing by trying it: `sv` said there was nothing it could not compare.
//!
//! A file of one of these names can ask for nothing, and then it is not named. Where that cannot be told, it is: "not
//! read" is true either way, and a list wrongly called whole is what this is here to stop.

use super::UnreadEcosystemDef;
use regex::Regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

const fn kind(
    name: &'static str,
    manifests: &'static [&'static str],
    lockfiles: &'static [&'static str],
) -> UnreadEcosystemDef {
    UnreadEcosystemDef {
        name,
        manifests,
        lockfiles,
    }
}

pub(super) const NAMED: &[UnreadEcosystemDef] = &[
    kind("CocoaPods", &["Podfile"], &["Podfile.lock"]),
    kind(
        "Carthage",
        &["Cartfile", "Cartfile.private"],
        &["Cartfile.resolved"],
    ),
    kind("Scala (sbt)", &["build.sbt"], &["build.sbt.lock"]),
    kind("Clojure (Leiningen)", &["project.clj"], &[]),
    kind("Clojure (deps.edn)", &["deps.edn"], &[]),
    kind("Perl (CPAN)", &["cpanfile"], &["cpanfile.snapshot"]),
    kind("R (renv)", &["renv.lock"], &[]),
    kind("Erlang (Rebar)", &["rebar.config"], &["rebar.lock"]),
    kind(
        "C and C++ (Conan)",
        &["conanfile.txt", "conanfile.py"],
        &["conan.lock"],
    ),
    kind("C and C++ (vcpkg)", &["vcpkg.json"], &[]),
    kind("Crystal (Shards)", &["shard.yml"], &["shard.lock"]),
    kind("Haskell (Cabal)", &["*.cabal"], &["cabal.project.freeze"]),
    kind("Haskell (Stack)", &["stack.yaml"], &["stack.yaml.lock"]),
    kind("Julia", &["Project.toml"], &["Manifest.toml"]),
    kind("OCaml (opam)", &["dune-project", "*.opam"], &[]),
    kind("Bower", &["bower.json"], &[]),
    kind("Elm", &["elm.json"], &[]),
    kind("Gleam", &["gleam.toml"], &["manifest.toml"]),
    kind("Zig", &["build.zig.zon"], &[]),
    kind("Nim (Nimble)", &["*.nimble"], &["nimble.lock"]),
    kind("Bazel", &["MODULE.bazel"], &["MODULE.bazel.lock"]),
    kind(GEMSPEC, &["*.gemspec"], &[]),
    kind("Java (Ivy)", &["ivy.xml"], &[]),
    kind(".NET (Paket)", &["paket.dependencies"], &["paket.lock"]),
];

const GEMSPEC: &str = "Ruby (gemspec)";

/// Whether the file at `path`, of the kind `name`, says that something is installed. One that cannot be read may.
pub(super) fn asks_for_packages(
    app_dir: &Path,
    name: &str,
    path: &str,
    files: &BTreeSet<&str>,
) -> bool {
    let Ok(text) = sv_frameworks::plain::read_to_string(app_dir.join(path)) else {
        return true;
    };
    let has = |any: &[&str]| any.iter().any(|word| text.contains(word));
    match name {
        // `{deps, []}` is what a new project is given.
        "Erlang (Rebar)" => {
            static DEPS: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\{\s*(?:deps|plugins|project_plugins)\s*,\s*\[\s*[^\]\s]")
                    .expect("a valid pattern")
            });
            DEPS.is_match(&text)
        }
        "Zig" => {
            static NONE: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\.dependencies\s*=\s*\.\{(?:\s|//[^\n]*\n)*\}")
                    .expect("a valid pattern")
            });
            has(&[".dependencies"]) && !NONE.is_match(&text)
        }
        // The language itself is asked for in the same words as a package.
        "Perl (CPAN)" => requires_more_than(&text, "perl"),
        "Nim (Nimble)" => requires_more_than(&text, "nim"),
        "C and C++ (Conan)" => has(&["requires"]),
        "C and C++ (vcpkg)" => has(&["\"dependencies\"", "\"features\""]),
        "Crystal (Shards)" => has(&["dependencies"]),
        // Written in capitals or not.
        "Haskell (Cabal)" => text.to_ascii_lowercase().contains("build-depends"),
        // A name other tools could give a file of their own.
        "Julia" => has(&["[deps]", "[weakdeps]", "[extras]"]),
        "OCaml (opam)" => has(&["depends", "depopts"]),
        "Bower" => has(&["ependencies\""]),
        "Gleam" => has(&["dependencies"]),
        "Bazel" => has(&["bazel_dep", "use_extension", "use_repo_rule"]),
        "Java (Ivy)" => has(&["<dependency"]),
        GEMSPEC => has(&["dependency"]) && !in_a_gemfile_lock(app_dir, path, files),
        _ => true,
    }
}

/// Whether a `requires` line (or `test_requires`, or `taskRequires`) names anything but the language.
fn requires_more_than(text: &str, language: &str) -> bool {
    text.lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| {
            line.to_ascii_lowercase()
                .split_once("requires")
                .map(|l| l.1.to_owned())
        })
        .any(|rest| {
            // Each quoted text that starts with a letter is a package's name, or a name with a version after it.
            let mut quoted = rest.split(['"', '\'']).skip(1).step_by(2);
            let none_quoted = !rest.contains(['"', '\'']);
            none_quoted
                || quoted.any(|q| {
                    let name = q
                        .trim_start()
                        .split([' ', '<', '>', '=', '~', '^', '#'])
                        .next();
                    name.is_some_and(|n| {
                        n != language && n.starts_with(|c: char| c.is_ascii_alphabetic())
                    })
                })
        })
}

/// Whether Bundler's lockfile, in the file's folder or one above it, says it covers the gem kept there: it writes the gem's folder
/// under `PATH`, and its packages with the rest. A lockfile that is only near it covers nothing of it.
fn in_a_gemfile_lock(app_dir: &Path, path: &str, files: &BTreeSet<&str>) -> bool {
    let here = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut above = Some(here);
    while let Some(dir) = above {
        let lock = super::join(dir, "Gemfile.lock");
        let from_there = match here
            .strip_prefix(dir)
            .map(|rest| rest.trim_start_matches('/'))
        {
            Some("") | None => ".",
            Some(rest) => rest,
        };
        if files.contains(lock.as_str())
            && sv_frameworks::plain::read_to_string(app_dir.join(&lock))
                .is_ok_and(|text| covers(&text, from_there))
        {
            return true;
        }
        above = (!dir.is_empty()).then(|| dir.rsplit_once('/').map_or("", |(up, _)| up));
    }
    false
}

fn covers(lock: &str, folder: &str) -> bool {
    let mut in_path = false;
    lock.lines().any(|line| {
        if !line.starts_with(' ') {
            in_path = line.trim_end() == "PATH";
        }
        in_path
            && line
                .trim()
                .strip_prefix("remote: ")
                .map(|r| r.trim_start_matches("./"))
                == Some(folder)
    })
}
