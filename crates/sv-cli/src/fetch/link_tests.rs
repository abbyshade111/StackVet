//! A link already under `stackvet-fetched` is never unpacked through (the review of 23 December 2026). The folder
//! `sv` is run in may be an app somebody sent, with a link by one of these names in it: the project was unpacked
//! wherever it pointed and, no longer under a folder named `stackvet-fetched`, was read as the person's own app.
#![cfg(unix)]

use super::*;

fn host() -> StandIn {
    StandIn::new(
        vec![Answer::Saved],
        archive(&[("project-main/app.py", "x = 1\n")], SHA),
    )
}

#[test]
fn a_link_at_any_level_is_refused_and_nothing_is_unpacked_where_it_points() {
    for level in [
        "stackvet-fetched",
        "stackvet-fetched/github.com",
        "stackvet-fetched/github.com/owner",
    ] {
        let base = scratch("fetch-link");
        let elsewhere = base.join("elsewhere");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let link = base.join("run-here").join(level);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();

        let mut via = host();
        let refused = fetch(&github(), &base.join("run-here"), &mut via)
            .err()
            .unwrap_or_else(|| panic!("{level}: unpacked through the link"));
        assert!(
            format!("{refused:#}").contains("is a link"),
            "{level}: {refused:#}"
        );
        assert_eq!(
            std::fs::read_dir(&elsewhere).unwrap().count(),
            0,
            "{level}: something was written where the link points"
        );
        assert!(via.asked.is_empty(), "{level}: nothing is downloaded first");
    }
}

#[test]
fn a_link_at_the_records_name_is_not_written_through() {
    let base = scratch("fetch-record-link");
    let parent = base.join("stackvet-fetched/github.com/owner");
    std::fs::create_dir_all(&parent).unwrap();
    // It leads nowhere, so a look that follows links sees nothing there.
    let target = base.join("made-by-the-link.json");
    std::os::unix::fs::symlink(&target, parent.join("project-0123456789ab.fetched.json")).unwrap();

    let fetched = fetch(&github(), &base, &mut host()).unwrap();

    assert!(!target.exists(), "the record was written through the link");
    assert_eq!(fetched.folder, parent.join("project-0123456789ab-2"));
    // The setup: this fetch has a record of its own, so it is read as a fetched project.
    assert!(record_for(&fetched.folder).is_some());
}

#[test]
fn a_fetch_into_real_folders_is_read_as_a_fetched_project() {
    let base = scratch("fetch-real");
    std::fs::create_dir_all(base.join("stackvet-fetched/github.com")).unwrap();
    let fetched = fetch(&github(), &base, &mut host()).unwrap();
    assert!(fetched.folder.join("app.py").is_file());
    assert!(record_for(&fetched.folder).is_some());
}
