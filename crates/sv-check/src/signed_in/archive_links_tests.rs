//! V5.2.5, an archive holding a symbolic link (ADR-161): asked only at level 3, credited in part when refused beside an
//! ordinary archive and an ordinary file after it, a finding when taken, and not assessed, with why, when the owner has
//! not said which formats the app unpacks or names only ones that hold no link here.

use super::super::fake_app::*;
use super::*;
use sv_manifest::ArchiveFormat::{self, Gzip, SevenZ, Tar, Zip};

fn unpacking(formats: Option<Vec<ArchiveFormat>>) -> UsersSection {
    let mut u = users();
    u.upload = vec![UploadSection {
        path: "/upload".into(),
        field: "file".into(),
        form: [("csrf_token".to_owned(), "{csrf}".to_owned())].into(),
        serves_at: Some("/files/{name}".into()),
        max_bytes: Some(UPLOAD_LIMIT as u64),
        unpacks_archives: formats,
        max_unpacked_bytes: Some(ARCHIVE_UNPACK_LIMIT),
        max_files: Some(ARCHIVE_FILE_LIMIT),
        accepts: None,
    }];
    u
}

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == ARCHIVE_LINK.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&str> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == ARCHIVE_LINK.rule_id)
        .map(|f| f.description.as_str())
        .collect()
}

fn unassessed(o: &Outcome) -> Vec<&str> {
    o.not_assessed
        .iter()
        .filter(|(r, _)| r.contains(REQUIREMENT))
        .map(|(_, why)| why.as_str())
        .collect()
}

#[test]
fn below_level_3_nothing_holding_a_link_is_sent_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let o = run_at_level(Flaws::default(), &unpacking(Some(vec![Zip, Tar])), level);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            o.verified
        );
        assert!(
            !o.steps
                .iter()
                .any(|s| s.contains("holding a symbolic link")),
            "level {level}: {:?}",
            o.steps
        );
        // The setup: the archives of V5.2.3 were sent, so the upload route was there to be asked.
        assert!(
            o.steps
                .iter()
                .any(|s| s == "uploaded an ordinary small zip to /upload"),
            "level {level}: {:?}",
            o.steps
        );
    }
}

#[test]
fn at_level_3_an_app_that_refuses_a_link_is_credited_in_part_for_each_format() {
    let o = run_at_level(Flaws::default(), &unpacking(Some(vec![Zip, Tar])), 3);
    let c = credits(&o);
    assert_eq!(c.len(), 2, "{c:?} / {:?}", unassessed(&o));
    for f in ["zip", "tar"] {
        assert!(
            c.contains(&format!(
                "a {f} holding a symbolic link, refused where an ordinary {f} and an ordinary file after it were \
                 accepted"
            )
            .as_str()),
            "{f}: {c:?}"
        );
    }
    assert!(
        found(&o).is_empty() && unassessed(&o).is_empty(),
        "{:?}",
        unassessed(&o)
    );
    assert!(credited_in_part(&o, ARCHIVE_LINK.rule_id));
    for f in ["zip", "tar"] {
        assert!(
            o.steps.iter().any(
                |s| s.starts_with(&format!("sent a {f} holding a symbolic link ("))
                    && s.ends_with(": refused")
            ),
            "{f}: {:?}",
            o.steps
        );
    }
}

#[test]
fn at_level_3_an_app_that_takes_a_link_has_a_finding_for_each_format() {
    let o = run_at_level(
        Flaws {
            archive_links_kept: true,
            ..Flaws::default()
        },
        &unpacking(Some(vec![Zip, Tar])),
        3,
    );
    let f = found(&o);
    assert_eq!(f.len(), 2, "{f:?}");
    // Each has a title, and so a review verdict, of its own (backlog 0935).
    let each: Vec<&Finding> = o
        .findings
        .iter()
        .filter(|f| f.rule_id == ARCHIVE_LINK.rule_id)
        .collect();
    crate::test_support::one_verdict_each(&each, 2);
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
    assert!(
        f.iter().all(|d| d.contains("unless the app needs links")),
        "{f:?}"
    );
    assert!(f.iter().any(|d| d.contains("unpacks zip files")), "{f:?}");
    assert!(f.iter().any(|d| d.contains("unpacks tar files")), "{f:?}");
}

#[test]
fn with_no_formats_said_it_is_not_assessed_with_how_to_say_them() {
    let o = run_at_level(Flaws::default(), &unpacking(None), 3);
    let u = unassessed(&o);
    assert!(
        u.iter().any(|why| why.contains("`unpacks-archives = [")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn only_formats_that_hold_no_link_here_leave_it_not_assessed_and_say_why() {
    let o = run_at_level(Flaws::default(), &unpacking(Some(vec![Gzip, SevenZ])), 3);
    let u = unassessed(&o);
    assert!(
        u.iter().any(|why| why.contains("unpacks only 7z and gzip")),
        "{u:?}"
    );
    assert!(
        o.steps
            .iter()
            .any(|s| s == "sent no gzip holding a link: a gzip holds one file, and no link"),
        "{:?}",
        o.steps
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn an_app_that_refuses_every_archive_is_not_assessed_not_credited() {
    let o = run_at_level(
        Flaws {
            refuses_archives: true,
            ..Flaws::default()
        },
        &unpacking(Some(vec![Zip])),
        3,
    );
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|why| why.starts_with("An ordinary small zip was not accepted")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn the_archives_hold_a_link_where_a_reader_looks_for_one() {
    // A zip: the second entry in the central directory, made on Unix with a link's mode, its data the target's name.
    let zip = with_link("zip").expect("a zip holds a link");
    let end = zip.len() - 22;
    let count = u16::from_le_bytes([zip[end + 10], zip[end + 11]]);
    assert_eq!(count, 2);
    let mut at = u32::from_le_bytes(zip[end + 16..end + 20].try_into().unwrap()) as usize;
    let mut modes = Vec::new();
    for _ in 0..count {
        let made_on = zip[at + 5];
        let mode = u32::from_le_bytes(zip[at + 38..at + 42].try_into().unwrap()) >> 16;
        let n = u16::from_le_bytes([zip[at + 28], zip[at + 29]]) as usize;
        modes.push((
            String::from_utf8_lossy(&zip[at + 46..at + 46 + n]).into_owned(),
            made_on,
            mode,
        ));
        at += 46 + n;
    }
    assert_eq!(
        modes,
        vec![(LINKED.to_owned(), 0, 0), (LINK.to_owned(), 3, 0o120_777)]
    );
    // A tar: the second header is of type `2`, with the target in the link-name field and a checksum that holds.
    let tar = with_link("tar").expect("a tar holds a link");
    let link = &tar[1024..1536];
    assert_eq!(&link[..LINK.len()], LINK.as_bytes());
    assert_eq!(link[156], b'2');
    assert_eq!(&link[157..157 + LINKED.len()], LINKED.as_bytes());
    let mut blank = link.to_vec();
    blank[148..156].copy_from_slice(b"        ");
    let sum: u32 = blank.iter().map(|&b| u32::from(b)).sum();
    let stated = u32::from_str_radix(std::str::from_utf8(&link[148..154]).unwrap(), 8).unwrap();
    assert_eq!(sum, stated);
    // A gzip and a 7z hold none here.
    assert!(with_link("gzip").is_none() && with_link("7z").is_none());
}

#[test]
fn a_refusal_that_was_a_full_quota_is_not_credited() {
    let users = unpacking(Some(vec![Zip, Tar]));
    let fresh = |quota: Option<usize>| {
        let mut app = FakeApp::new(Flaws::default());
        app.upload_quota = quota;
        app
    };
    // The setup: a correct app is credited for both formats when nothing fills it, and at level 2, where this check
    // does not run, it holds the files every other check left.
    let mut app = fresh(None);
    let o = run_app_at_level(&mut app, &users, 3);
    assert_eq!(credits(&o).len(), 2, "{:?}", unassessed(&o));
    let mut app = fresh(None);
    run_app_at_level(&mut app, &users, 2);
    let before = app.uploads.len();
    // Room for one file more, this check's ordinary tar (the formats go in name order): the tar holding a link is
    // refused, and so is the ordinary file after it, and then the ordinary zip, so nothing is credited.
    let mut app = fresh(Some(before + 1));
    let o = run_app_at_level(&mut app, &users, 3);
    let at = o
        .steps
        .iter()
        .position(|s| s.starts_with("signed in as A-ARCHIVE-LINKS"))
        .expect("the setup: this check signed in");
    assert_eq!(
        o.steps.get(at + 1).map(String::as_str),
        Some("uploaded an ordinary small tar to /upload"),
        "the setup: this check's ordinary tar was taken: {:?}",
        &o.steps[at..]
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
    let u = unassessed(&o);
    assert!(
        u.iter().any(|w| w.contains("but so was an ordinary GIF")),
        "{u:?}"
    );
    assert!(
        u.iter()
            .any(|w| w.starts_with("An ordinary small zip was not accepted")),
        "{u:?}"
    );
}
