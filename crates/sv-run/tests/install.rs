//! The install step (ADR-052), against a real container backend: an app that needs a package starts
//! only because `sv` installed it first, the package was downloaded in that run and reached the app, and a second
//! run with the same files reuses the first one's download. The install container's mounts and options are tested
//! without a backend in `sv_run::install`; this is the part that cannot be: that the packages really
//! arrive, read-only, in an app that still has no network. Without a container backend it says so
//! and checks the honest-absence path, as the fence tests do.

use std::path::{Path, PathBuf};
use std::process::Command;
use sv_check::probes::ProbeRequest;
use sv_frameworks::{paths::Canonical, scratch::Scratch};
use sv_manifest::Manifest;
use sv_run::{
    Backend, CannotRun, RunPlan,
    docker::DockerBackend,
    install::{Ecosystem, volume_name},
};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/install-app")
}

fn plan(dir: &Path) -> RunPlan {
    let manifest = Manifest::load(&dir.join("stackvet.toml")).expect("install fixture manifest");
    RunPlan::from_manifest(&manifest, dir).expect("install fixture declares how to run")
}

/// The fixture in a folder of its own, with a `requirements.txt` no earlier run has had: the same packages, under a
/// comment that is different each time. `sv` names a download from that file, so the fixture's own file would find the
/// one an earlier run left, and a broken download would pass (backlog 1099).
fn never_installed_before() -> (Scratch, PathBuf) {
    let scratch = Scratch::new(format!("sv-install-fresh-{}", std::process::id()));
    for file in ["app.py", "stackvet.toml"] {
        std::fs::copy(fixture().join(file), scratch.join(file)).unwrap();
    }
    let packages = std::fs::read_to_string(fixture().join("requirements.txt")).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    std::fs::write(
        scratch.join("requirements.txt"),
        format!("# {} {}\n{packages}", std::process::id(), now.as_nanos()),
    )
    .unwrap();
    let dir = scratch.canonical().expect("the setup: the folder resolves");
    (scratch, dir)
}

/// The volume this test's install fills, removed when the test ends, however it ends: each run makes one of its own.
struct Download(String);

impl Drop for Download {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["volume", "rm", "-f", &self.0])
            .output();
    }
}

fn home() -> ProbeRequest {
    ProbeRequest {
        id: "home".into(),
        method: "GET".into(),
        path: "/".into(),
        headers: Vec::new(),
        body: None,
    }
}

#[test]
fn an_app_that_needs_a_package_starts_with_it_installed_and_a_second_run_reuses_the_download() {
    let (_scratch, dir) = never_installed_before();
    let plan = plan(&dir);
    assert!(plan.install, "the fixture asks for the install step");
    let backend = DockerBackend::new();
    if let Err(absent) = backend.available() {
        println!("no container backend here; checking the honest-absence path instead");
        sv_check::test_support::backend_may_be_absent();
        assert!(matches!(absent, CannotRun::NoBackend { .. }));
        return;
    }
    println!("container backend present; installing and running the fixture app for real");
    sv_run::test_support::assert_reaches_containers(&dir);
    let requirements = std::fs::read(dir.join("requirements.txt")).unwrap();
    let download = Download(volume_name(Ecosystem::Python, &plan.image, &[requirements]));

    let first = backend
        .run(&plan, &[home()])
        .expect("the fixture app should come up");
    assert!(first.healthy);
    assert_eq!(
        first.installed,
        vec![(Ecosystem::Python, false)],
        "the first run must download the package, or this test says nothing of downloading"
    );
    assert_eq!(
        first.container.volumes_kept,
        vec![download.0.clone()],
        "the setup: the volume removed at the end is the one this run filled"
    );
    let page = first
        .probe_responses
        .iter()
        .find(|r| r.id == "home")
        .expect("the home page answered");
    assert!(
        page.body.contains("install fixture: six 1.16.0"),
        "the installed package reached the app: {}",
        page.body
    );
    // The app itself is still fenced.
    assert_eq!(first.fence, sv_run::Fence::DockerInternalNetwork);

    let second = backend
        .run(&plan, &[home()])
        .expect("the fixture app should come up again");
    assert_eq!(
        second.installed,
        vec![(Ecosystem::Python, true)],
        "the same files in the same image reuse the first download"
    );
}

#[test]
fn without_install_the_same_app_cannot_start_because_its_package_is_missing() {
    let mut plan = plan(&fixture());
    plan.install = false;
    let backend = DockerBackend::new();
    if backend.available().is_err() {
        println!("no container backend here; nothing to compare");
        sv_check::test_support::backend_may_be_absent();
        return;
    }
    match backend
        .run(&plan, &[home()])
        .map_err(|failed| failed.reason)
    {
        Err(CannotRun::NeverReady { detail, .. }) => {
            assert!(detail.contains("six"), "{detail}")
        }
        other => panic!("without the install step the app must not start: {other:?}"),
    }
}
