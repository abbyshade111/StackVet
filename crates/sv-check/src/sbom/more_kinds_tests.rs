//! What .NET, Dart, Swift, Maven, and an unlocked Gradle build say they install (backlog 0892; ADR-189), and what is said of
//! what they leave out.

use super::*;
use crate::sbom::{build, completeness_verified};

struct App(crate::test_support::Scratch);

impl App {
    fn new(name: &str, files: &[(&str, &str)]) -> App {
        let app = App(crate::test_support::scratch(name));
        for (path, text) in files {
            let path = app.0.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        app
    }

    fn sbom(&self) -> Sbom {
        build(&self.0)
    }
}

/// Each package as `name version`, with `?` after one that is only asked for.
fn listed(sbom: &Sbom) -> Vec<String> {
    (sbom.components.iter())
        .map(|c| {
            let asked = if c.source == VersionSource::Declared {
                "?"
            } else {
                ""
            };
            format!("{} {}{asked}", c.name, c.version)
        })
        .collect()
}

fn unread(sbom: &Sbom) -> String {
    let why: Vec<&str> = sbom.unread.iter().map(|(_, why)| why.as_str()).collect();
    why.join("\n")
}

const CSPROJ: &str = r#"<Project Sdk="Microsoft.NET.Sdk.Web">
  <ItemGroup>
    <PackageReference Include="Newtonsoft.Json" Version="12.0.1" />
    <PackageReference Include='Serilog'><Version>[3.1.1]</Version><PrivateAssets>all</PrivateAssets></PackageReference>
    <PackageReference Include="Polly" Version="8.*" />
    <PackageReference Include="Dapper" Version="$(DapperVersion)" />
    <!-- <PackageReference Include="Old.One" Version="1.0.0" /> -->
  </ItemGroup>
</Project>"#;

const NUGET_LOCK: &str = r#"{"version": 1, "dependencies": {
  "net8.0": {
    "Newtonsoft.Json": {"type": "Direct", "requested": "[12.0.1, )", "resolved": "12.0.1", "contentHash": "x"},
    "System.Memory": {"type": "Transitive", "resolved": "4.5.4"},
    "shop.core": {"type": "Project", "dependencies": {"Newtonsoft.Json": "[12.0.1, )"}}
  },
  "net8.0/linux-x64": {"System.Memory": {"type": "Transitive", "resolved": "4.5.4"}}
}}"#;

#[test]
fn a_dotnet_lockfile_lists_what_is_installed_once_and_not_the_apps_own_projects() {
    let app = App::new(
        "nuget-lock",
        &[
            ("Api/Api.csproj", CSPROJ),
            ("Api/packages.lock.json", NUGET_LOCK),
        ],
    );
    let sbom = app.sbom();
    assert_eq!(
        listed(&sbom),
        ["Newtonsoft.Json 12.0.1", "System.Memory 4.5.4"]
    );
    assert!(sbom.is_complete(), "{}", unread(&sbom));
    assert_eq!(sbom.lockfiles, ["Api/packages.lock.json"]);
    assert_eq!(
        sbom.components[0].purl(),
        "pkg:nuget/Newtonsoft.Json@12.0.1"
    );
    assert_eq!(
        sbom.read_from["pkg:nuget/System.Memory@4.5.4"],
        ["Api/packages.lock.json"]
    );
    // The project file was not held to it, and the report says so and no more.
    let [d] = sbom.disagreements.as_slice() else {
        panic!("{:?}", sbom.disagreements)
    };
    assert!(d.comparison.not_all_compared() && !d.differs());
    assert!(completeness_verified(&sbom).is_some());
}

#[test]
fn a_dotnet_project_with_no_lockfile_lists_what_it_writes_out_as_asked_for_and_names_the_rest() {
    let app = App::new("nuget-none", &[("Api.csproj", CSPROJ)]);
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["Newtonsoft.Json 12.0.1?", "Serilog 3.1.1?"]);
    let why = unread(&sbom);
    for said in [
        "`Api.csproj` has no lockfile",
        "2 packages are",
        "(Dapper, Polly)",
        "--use-lock-file",
    ] {
        assert!(why.contains(said), "{said}: {why}");
    }
    assert!(!why.contains("Old.One"), "{why}");
    assert!(!sbom.is_complete() && completeness_verified(&sbom).is_none());
}

#[test]
fn versions_kept_for_every_project_in_one_file_are_read_for_the_project_that_uses_them() {
    let props = r#"<Project><ItemGroup><PackageVersion Include="serilog" Version="3.1.1" />
        <PackageVersion Include="Unused" Version="1.0.0" /></ItemGroup></Project>"#;
    let uses =
        r#"<Project><ItemGroup><PackageReference Include="Serilog" /></ItemGroup></Project>"#;
    let app = App::new(
        "nuget-central",
        &[
            ("Directory.Packages.props", props),
            ("src/Api/Api.csproj", uses),
        ],
    );
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["Serilog 3.1.1?"]);
    assert_eq!(sbom.unread.len(), 1, "{}", unread(&sbom));

    // With no project below it, nothing says what is used.
    let alone = App::new(
        "nuget-central-alone",
        &[("Directory.Packages.props", props)],
    );
    assert!(!alone.sbom().is_complete());
}

#[test]
fn packages_config_is_a_list_of_what_is_installed() {
    let config = r#"<?xml version="1.0"?><packages>
        <package id="jQuery" version="3.3.1" targetFramework="net48" />
        <package id="log4net" version="2.0.8" targetFramework="net48" /></packages>"#;
    let project = "<Project><ItemGroup><Reference Include=\"log4net\" /></ItemGroup></Project>";
    let app = App::new(
        "nuget-config",
        &[("Web/Web.csproj", project), ("Web/packages.config", config)],
    );
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["jQuery 3.3.1", "log4net 2.0.8"]);
    assert!(sbom.is_complete(), "{}", unread(&sbom));
}

const PUBSPEC_LOCK: &str = r#"# Generated by pub
packages:
  flutter:
    dependency: "direct main"
    description: flutter
    source: sdk
    version: "0.0.0"
  http:
    dependency: "direct main"
    description:
      name: http
      url: "https://pub.dev"
    source: hosted
    version: "0.13.2+1"
sdks:
  dart: ">=3.0.0 <4.0.0"
"#;

#[test]
fn a_dart_lockfile_lists_what_pub_installs_and_not_the_kit_it_comes_with() {
    let app = App::new(
        "pub",
        &[
            ("app/pubspec.yaml", "dependencies:\n  http: ^0.13.0\n"),
            ("app/pubspec.lock", PUBSPEC_LOCK),
        ],
    );
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["http 0.13.2+1"]);
    assert_eq!(sbom.components[0].purl(), "pkg:pub/http@0.13.2%2B1");
    assert!(sbom.is_complete(), "{}", unread(&sbom));

    let from_a_repository = format!(
        "{}  ours:\n    dependency: \"direct main\"\n    description:\n      url: \"https://example.com/ours.git\"\n    source: git\n    version: \"1.0.0\"\n",
        PUBSPEC_LOCK.split("sdks:").next().unwrap()
    );
    let app = App::new(
        "pub-git",
        &[
            ("pubspec.yaml", "name: x\n"),
            ("pubspec.lock", &from_a_repository),
        ],
    );
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["http 0.13.2+1"]);
    assert!(
        unread(&sbom).contains("one package") || unread(&sbom).contains("1 package"),
        "{}",
        unread(&sbom)
    );
    assert!(unread(&sbom).contains("(ours)"), "{}", unread(&sbom));
}

#[test]
fn swift_names_a_package_by_its_address_in_each_form_it_has_written() {
    let new = r#"{"pins": [
        {"identity": "swift-nio", "kind": "remoteSourceControl", "location": "https://github.com/apple/swift-nio.git",
         "state": {"revision": "a", "version": "2.40.0"}},
        {"identity": "vapor", "kind": "remoteSourceControl", "location": "git@GitHub.com:vapor/vapor.git",
         "state": {"revision": "b", "version": "4.60.2"}}], "version": 2}"#;
    let old = r#"{"object": {"pins": [
        {"package": "NIO", "repositoryURL": "https://github.com/apple/swift-nio", "state": {"branch": null, "revision": "a", "version": "2.40.0"}},
        {"package": "Ours", "repositoryURL": "https://github.com/us/ours", "state": {"branch": "main", "revision": "c", "version": null}}
      ]}, "version": 1}"#;
    let app = App::new(
        "swift",
        &[("Package.swift", "// swift"), ("Package.resolved", new)],
    );
    let sbom = app.sbom();
    assert_eq!(
        listed(&sbom),
        [
            "github.com/apple/swift-nio 2.40.0",
            "github.com/vapor/vapor 4.60.2"
        ]
    );
    assert_eq!(
        sbom.components[0].purl(),
        "pkg:swift/github.com/apple/swift-nio@2.40.0"
    );
    assert!(sbom.is_complete(), "{}", unread(&sbom));

    // An app made in Xcode, which has no Package.swift.
    let place = "Shop.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved";
    let app = App::new("xcode", &[(place, old)]);
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["github.com/apple/swift-nio 2.40.0"]);
    assert!(
        unread(&sbom).contains("(github.com/us/ours)"),
        "{}",
        unread(&sbom)
    );
    // Nobody's name or password in an address is ever part of a package's name.
    assert_eq!(
        swift_name("https://someone:word@github.com/a/b.git").as_deref(),
        Some("github.com/a/b")
    );
    assert_eq!(swift_name("../b"), None);
}

#[test]
fn a_pom_lists_the_versions_it_writes_out_as_asked_for() {
    let pom = r#"<project>
  <parent><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-parent</artifactId><version>3.2.0</version></parent>
  <properties><log4j.version>2.14.1</log4j.version></properties>
  <dependencyManagement><dependencies>
    <dependency><groupId>com.a</groupId><artifactId>used</artifactId><version>1.0</version></dependency>
    <dependency><groupId>com.a</groupId><artifactId>unused</artifactId><version>1.0</version></dependency>
  </dependencies></dependencyManagement>
  <dependencies>
    <dependency><groupId>org.apache.logging.log4j</groupId><artifactId>log4j-core</artifactId><version>${log4j.version}</version></dependency>
    <dependency><groupId>com.a</groupId><artifactId>used</artifactId></dependency>
    <dependency><groupId>org.springframework.boot</groupId><artifactId>spring-boot-starter-web</artifactId></dependency>
    <dependency><groupId>com.a</groupId><artifactId>moves</artifactId><version>[1.0,2.0)</version></dependency>
  </dependencies>
</project>"#;
    let app = App::new("pom", &[("pom.xml", pom)]);
    let sbom = app.sbom();
    assert_eq!(
        listed(&sbom),
        [
            "com.a:used 1.0?",
            "org.apache.logging.log4j:log4j-core 2.14.1?"
        ]
    );
    assert_eq!(
        sbom.components[1].purl(),
        "pkg:maven/org.apache.logging.log4j/log4j-core@2.14.1"
    );
    let why = unread(&sbom);
    assert!(
        why.contains("(com.a:moves, org.springframework.boot:spring-boot-starter-web)"),
        "{why}"
    );
    assert!(
        !why.contains("unused") && !why.contains("starter-parent"),
        "{why}"
    );
    assert!(!sbom.is_complete());
}

#[test]
fn a_gradle_build_with_no_lockfile_lists_the_versions_it_writes_out_as_asked_for() {
    let build_file = "plugins { id 'java' }\ndependencies {\n    implementation 'org.yaml:snakeyaml:1.30'\n    implementation 'com.a:moves:1.+'\n    implementation platform('com.a:bom:4.0')\n    implementation 'com.a:from-bom'\n}\n";
    let app = App::new("gradle-none", &[("build.gradle", build_file)]);
    let sbom = app.sbom();
    assert_eq!(listed(&sbom), ["org.yaml:snakeyaml 1.30?"]);
    let why = unread(&sbom);
    assert!(why.contains("(com.a:from-bom, com.a:moves)"), "{why}");
    assert!(why.contains("--write-locks"), "{why}");
}

/// Files made to look like a complete list (ADR-169): none earns the credit for one.
#[test]
fn a_lockfile_that_says_nothing_of_what_is_installed_never_makes_the_list_complete() {
    let own_only = r#"{"version":1,"dependencies":{"net8.0":{"shop.core":{"type":"Project"}}}}"#;
    let npm =
        r#"{"lockfileVersion":3,"packages":{"":{},"node_modules/left-pad":{"version":"1.3.0"}}}"#;
    for (what, manifest, lockfile, text) in [
        ("empty", "Api.csproj", "packages.lock.json", ""),
        (
            "no packages",
            "Api.csproj",
            "packages.lock.json",
            r#"{"version":1,"dependencies":{}}"#,
        ),
        ("own projects", "Api.csproj", "packages.lock.json", own_only),
        (
            "not a lockfile",
            "Api.csproj",
            "packages.lock.json",
            r#"{"dependencies":["x"]}"#,
        ),
        (
            "an empty pub list",
            "pubspec.yaml",
            "pubspec.lock",
            "packages: {}\n",
        ),
        ("no pub list", "pubspec.yaml", "pubspec.lock", "sdks: {}\n"),
        (
            "no pins",
            "Package.swift",
            "Package.resolved",
            r#"{"pins":[],"version":2}"#,
        ),
        ("not JSON", "Package.swift", "Package.resolved", "pins"),
    ] {
        let app = App::new(
            "says-nothing",
            &[
                ("package.json", "{}"),
                ("package-lock.json", npm),
                (manifest, "x"),
                (lockfile, text),
            ],
        );
        let sbom = app.sbom();
        assert_eq!(listed(&sbom), ["left-pad 1.3.0"], "{what}");
        assert!(
            unread(&sbom).contains(lockfile),
            "{what}: {}",
            unread(&sbom)
        );
        assert!(completeness_verified(&sbom).is_none(), "{what}");
    }
}

#[test]
fn a_lockfile_for_one_project_says_nothing_for_the_project_beside_it() {
    let app = App::new(
        "one-of-two",
        &[
            ("Api/Api.csproj", CSPROJ),
            ("Api/packages.lock.json", NUGET_LOCK),
            ("Jobs/Jobs.csproj", CSPROJ),
        ],
    );
    let sbom = app.sbom();
    assert!(!sbom.is_complete());
    assert!(
        unread(&sbom).contains("`Jobs/Jobs.csproj`"),
        "{}",
        unread(&sbom)
    );
    assert!(
        !unread(&sbom).contains("Api/Api.csproj"),
        "{}",
        unread(&sbom)
    );
}

/// `packages.lock.json` holds one project's packages, and does not say whose.
#[test]
fn two_projects_in_one_folder_are_not_both_covered_by_one_lockfile() {
    let two = [
        ("Api.csproj", CSPROJ),
        ("Jobs.csproj", CSPROJ),
        ("packages.lock.json", NUGET_LOCK),
    ];
    let sbom = App::new("one-folder", &two).sbom();
    assert!(!sbom.is_complete());
    assert!(
        unread(&sbom).contains("`Jobs.csproj` is in one folder with another project"),
        "{}",
        unread(&sbom)
    );

    // Each with one of its own is whole.
    let own = [
        ("Api.csproj", CSPROJ),
        ("My Jobs.csproj", CSPROJ),
        ("packages.Api.lock.json", NUGET_LOCK),
        ("packages.My_Jobs.lock.json", NUGET_LOCK),
    ];
    let sbom = App::new("one-folder-own", &own).sbom();
    assert!(sbom.is_complete(), "{}", unread(&sbom));
    assert_eq!(sbom.lockfiles.len(), 2, "{:?}", sbom.lockfiles);
}

#[test]
fn packages_config_is_read_as_itself_beside_a_lockfile() {
    let config = r#"<packages><package id="log4net" version="2.0.8" /></packages>"#;
    let files = [
        ("Web.csproj", CSPROJ),
        ("packages.config", config),
        ("packages.lock.json", NUGET_LOCK),
    ];
    let sbom = App::new("config-and-lock", &files).sbom();
    assert!(
        listed(&sbom).contains(&"log4net 2.0.8".to_owned()),
        "{:?}",
        listed(&sbom)
    );
}

/// An app made in Xcode whose list of packages was never kept: the project itself says it asks for some.
#[test]
fn an_xcode_project_that_asks_for_packages_and_keeps_no_list_is_named() {
    let project = "/* Begin XCRemoteSwiftPackageReference section */\nrepositoryURL = \"https://github.com/apple/swift-nio\";\n";
    let place = "Shop.xcodeproj/project.pbxproj";
    let sbom = App::new("xcode-none", &[(place, project)]).sbom();
    assert!(!sbom.is_complete());
    assert!(
        unread(&sbom).contains(place) && unread(&sbom).contains("in Xcode"),
        "{}",
        unread(&sbom)
    );
    // One that asks for none says nothing.
    let sbom = App::new("xcode-asks-none", &[(place, "// !$*UTF8*$!")]).sbom();
    assert!(sbom.unread.is_empty(), "{}", unread(&sbom));
}
