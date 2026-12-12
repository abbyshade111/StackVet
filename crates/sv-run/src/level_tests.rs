//! The level stackvet.toml holds the app to reaches the run's plan (ADR-161), so the level 3 probes run when the
//! owner asks for level 3 and not otherwise, and the run's own call hands it on to the checks.

use super::RunPlan;
use std::path::Path;
use sv_manifest::Manifest;

fn plan_at(level: Option<u8>) -> RunPlan {
    let mut m = Manifest::default();
    m.stack.run.image = Some("python:3.12".to_owned());
    m.stack.run.start = Some("gunicorn app:app".to_owned());
    m.app.level = level;
    RunPlan::from_manifest(&m, Path::new("/tmp/app")).expect("a plan")
}

#[test]
fn the_plan_holds_the_level_stackvet_toml_asks_for_and_never_less_than_its_answers_set() {
    assert_eq!(plan_at(Some(3)).level, 3);
    // Nothing said of the data the app holds is level 2 (ADR-024), and a level asked for only ever raises it.
    assert_eq!(plan_at(None).level, 2);
    assert_eq!(plan_at(Some(1)).level, 2);
}

#[test]
fn the_run_hands_the_plan_s_level_to_the_checks() {
    // Read from the source, as the fence tests read theirs: the one place the run builds the checks' plan is a
    // Docker run, which a test without Docker cannot reach.
    let source = include_str!("docker.rs");
    let at = source
        .find("&sv_check::script::Plan {")
        .expect("the run builds the checks' plan");
    let built = &source[at..at + source[at..].find("},").expect("its end")];
    assert!(built.contains("level: plan.level,"), "{built}");
}
