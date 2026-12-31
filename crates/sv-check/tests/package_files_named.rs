//! A package file of a kind `sv` reads nothing of is named, and the list beside it is never called whole (backlog 1072).
//! Each is put beside an npm app that is locked and clean, which is the app that was told nothing was left out.

use std::path::Path;
use sv_check::{advisories, sbom};
use sv_frameworks::scratch::Scratch;

/// A file of each kind that asks for a package, as its own tool writes one.
const ASKS: &[(&str, &str, &str)] = &[
    (
        "Podfile",
        "CocoaPods",
        "target 'Shop' do\n  use_react_native!\nend\n",
    ),
    (
        "Cartfile",
        "Carthage",
        "github \"Alamofire/Alamofire\" ~> 5.5\n",
    ),
    (
        "build.sbt",
        "Scala (sbt)",
        "libraryDependencies += \"org.typelevel\" %% \"cats-core\" % \"2.9.0\"\n",
    ),
    (
        "project.clj",
        "Clojure (Leiningen)",
        "(defproject x \"1\" :dependencies [[ring \"1.9.0\"]])\n",
    ),
    (
        "deps.edn",
        "Clojure (deps.edn)",
        "{:deps {ring/ring-core {:mvn/version \"1.9.0\"}}}\n",
    ),
    (
        "cpanfile",
        "Perl (CPAN)",
        "requires 'perl', '5.30';\nrequires 'Mojolicious', '9.0';\n",
    ),
    (
        "renv.lock",
        "R (renv)",
        "{\"Packages\":{\"shiny\":{\"Version\":\"1.7.0\"}}}\n",
    ),
    (
        "rebar.config",
        "Erlang (Rebar)",
        "{erl_opts, [debug_info]}.\n{deps, [\n  {cowboy, \"2.9.0\"}\n]}.\n",
    ),
    (
        "conanfile.txt",
        "C and C++ (Conan)",
        "[requires]\nopenssl/1.1.1k\n",
    ),
    (
        "conanfile.py",
        "C and C++ (Conan)",
        "class A(ConanFile):\n    requires = \"zlib/1.2.11\"\n",
    ),
    (
        "vcpkg.json",
        "C and C++ (vcpkg)",
        "{\"name\":\"x\",\"dependencies\":[\"openssl\"]}\n",
    ),
    (
        "shard.yml",
        "Crystal (Shards)",
        "name: x\ndependencies:\n  kemal:\n    github: kemalcr/kemal\n",
    ),
    (
        "shop.cabal",
        "Haskell (Cabal)",
        "executable shop\n  Build-Depends: base, warp\n",
    ),
    ("stack.yaml", "Haskell (Stack)", "resolver: lts-20.0\n"),
    (
        "Project.toml",
        "Julia",
        "[deps]\nHTTP = \"cd3eb016-35fb-5094-929b-558a96fad6f3\"\n",
    ),
    (
        "dune-project",
        "OCaml (opam)",
        "(lang dune 3.0)\n(package (name x) (depends dream))\n",
    ),
    ("shop.opam", "OCaml (opam)", "depends: [ \"dream\" ]\n"),
    (
        "bower.json",
        "Bower",
        "{\"name\":\"x\",\"dependencies\":{\"jquery\":\"1.8.0\"}}\n",
    ),
    ("elm.json", "Elm", "{\"type\":\"application\"}\n"),
    (
        "gleam.toml",
        "Gleam",
        "name = \"x\"\n[dependencies]\nwisp = \"~> 0.1\"\n",
    ),
    (
        "build.zig.zon",
        "Zig",
        ".{ .name = \"x\", .dependencies = .{ .zap = .{ .url = \"https://example.com\" } } }\n",
    ),
    (
        "shop.nimble",
        "Nim (Nimble)",
        "requires \"nim >= 1.6.0\", \"jester >= 0.5\"\n",
    ),
    (
        "MODULE.bazel",
        "Bazel",
        "module(name = \"x\")\nbazel_dep(name = \"rules_go\", version = \"0.39.1\")\n",
    ),
    (
        "shop.gemspec",
        "Ruby (gemspec)",
        "Gem::Specification.new { |s| s.add_dependency 'rack', '2.0.1' }\n",
    ),
    (
        "ivy.xml",
        "Java (Ivy)",
        "<ivy-module><dependencies><dependency org=\"a\" name=\"b\" rev=\"1\"/></dependencies></ivy-module>\n",
    ),
    (
        "paket.dependencies",
        ".NET (Paket)",
        "source https://api.nuget.org/v3/index.json\nnuget Newtonsoft.Json\n",
    ),
];

fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// An npm app, locked and clean, with these files beside it.
fn app(files: &[(&str, &str)]) -> Scratch {
    let dir = Scratch::new(format!("sv-package-files-{}", std::process::id()));
    write(
        dir.path(),
        "package.json",
        r#"{"name":"d","dependencies":{"left-pad":"1.3.0"}}"#,
    );
    write(
        dir.path(),
        "package-lock.json",
        r#"{"lockfileVersion":3,"packages":{"":{"name":"d","dependencies":{"left-pad":"1.3.0"}},"node_modules/left-pad":{"version":"1.3.0"}}}"#,
    );
    for (file, text) in files {
        write(dir.path(), file, text);
    }
    dir
}

/// What the list says it could not read, and whether each of V15.1.2 and V15.2.1 is credited.
fn said(files: &[(&str, &str)]) -> (String, bool, bool) {
    let dir = app(files);
    let list = sbom::build(dir.path());
    assert_eq!(list.components.len(), 1, "the setup: {list:?}");
    let database: Vec<advisories::Advisory> = vec![
        serde_json::from_value(serde_json::json!({
            "id": "T-1", "affected": [{"package": {"ecosystem": "npm", "name": "lodash"},
                "ranges": [{"type": "ECOSYSTEM", "events": [{"introduced": "0"}, {"fixed": "4.17.21"}]}]}]
        }))
        .unwrap(),
    ];
    let unread: Vec<String> = (list.unread.iter())
        .map(|(k, why)| format!("{k}: {why}"))
        .collect();
    (
        unread.join("\n"),
        sbom::completeness_verified(&list).is_some(),
        !advisories::audit(&list, &database).verified.is_empty(),
    )
}

#[test]
fn a_package_file_of_any_kind_is_named_and_neither_requirement_is_credited() {
    // The control: with nothing beside it, both are.
    assert_eq!(said(&[]), (String::new(), true, true));
    for (file, kind, text) in ASKS {
        for place in [file.to_string(), format!("services/shop/{file}")] {
            let (unread, inventory, known) = said(&[(&place, text)]);
            assert!(
                unread.contains(&format!("{kind}: `{place}` declares")),
                "{place}: {unread:?}"
            );
            assert!(!inventory && !known, "{place}: {inventory} {known}");
        }
    }
    // Packages named through a word of the file's own, which `sv` does not follow.
    let (unread, ..) = said(&[("shop.nimble", "requires ourPackages\n")]);
    assert!(unread.contains("Nim (Nimble)"), "{unread:?}");
}

/// A file that asks for nothing takes nothing away from an app that is whole.
#[test]
fn a_file_that_asks_for_no_package_is_not_named() {
    for (file, text) in [
        ("rebar.config", "{erl_opts, [debug_info]}.\n{deps, []}.\n"),
        (
            "build.zig.zon",
            ".{ .name = \"x\",\n .dependencies = .{\n  // zig fetch --save <url>\n },\n}\n",
        ),
        (
            "cpanfile",
            "requires 'perl', '5.30';\n# requires 'Mojolicious';\n",
        ),
        (
            "shop.nimble",
            "version = \"1.0\"\nrequires \"nim >= 1.6.0\"\n",
        ),
        ("conanfile.py", "class A(ConanFile):\n    name = \"x\"\n"),
        ("vcpkg.json", "{\"name\":\"x\"}\n"),
        ("shard.yml", "name: x\nversion: 1.0.0\n"),
        ("shop.cabal", "name: shop\n"),
        ("Project.toml", "[settings]\nname = \"another tool's\"\n"),
        ("dune-project", "(lang dune 3.0)\n"),
        ("bower.json", "{\"name\":\"x\"}\n"),
        ("gleam.toml", "name = \"x\"\n"),
        ("MODULE.bazel", "module(name = \"x\")\n"),
        (
            "shop.gemspec",
            "Gem::Specification.new { |s| s.name = 'shop' }\n",
        ),
        ("ivy.xml", "<ivy-module/>\n"),
        ("Podfile.md", "about pods\n"),
        (
            "node_modules/x/bower.json",
            "{\"dependencies\":{\"jquery\":\"1.8.0\"}}\n",
        ),
    ] {
        assert_eq!(said(&[(file, text)]), (String::new(), true, true), "{file}");
    }
}

const GEM: &str = "Gem::Specification.new { |s| s.add_dependency 'rack', '2.0.1' }\n";

fn gemfile_lock(gem_at: &str) -> String {
    format!(
        "PATH\n  remote: {gem_at}\n  specs:\n    shop (1.0)\n      rack\n\nGEM\n  remote: https://rubygems.org/\n  specs:\n\nPLATFORMS\n  ruby\n"
    )
}

fn names_the_gem(files: &[(&str, &str)]) -> bool {
    let dir = app(files);
    let list = sbom::build(dir.path());
    list.unread.iter().any(|(kind, _)| kind == "Ruby (gemspec)")
}

/// Bundler's lockfile says which gems kept in the app it covers. One that is only beside a gem covers nothing of it.
#[test]
fn a_gemspec_is_read_already_only_where_a_lockfile_says_it_covers_it() {
    for (place, remote, named) in [
        ("shop.gemspec", ".", false),
        ("engines/shop/shop.gemspec", "engines/shop", false),
        ("engines/shop/shop.gemspec", "./engines/shop", false),
        ("engines/shop/shop.gemspec", "engines/other", true),
        ("shop.gemspec", "engines/shop", true),
    ] {
        let lock = gemfile_lock(remote);
        let files = [
            (place, GEM),
            ("Gemfile", "gemspec\n"),
            ("Gemfile.lock", lock.as_str()),
        ];
        assert_eq!(names_the_gem(&files), named, "{place}, covered: {remote}");
    }
    // A git address written like the folder is not the folder.
    let git = gemfile_lock("engines/shop").replace("PATH", "GIT");
    assert!(names_the_gem(&[
        ("engines/shop/shop.gemspec", GEM),
        ("Gemfile", "\n"),
        ("Gemfile.lock", &git)
    ]));
}

/// A file that is there and cannot be read may ask for anything.
#[test]
fn a_file_that_cannot_be_read_is_named() {
    let dir = app(&[]);
    std::fs::write(dir.path().join("bower.json"), [0xff, 0xfe, 0x00, 0xd8]).unwrap();
    let list = sbom::build(dir.path());
    assert!(
        list.unread.iter().any(|(kind, _)| kind == "Bower"),
        "{:?}",
        list.unread
    );
}
