//! The plain helpers, each held beside it (backlog 0944). The first weekly Mutants run changed 66 lines of
//! `plain.rs` with no test in this crate noticing: the SHA-256 was held only by a test in `sv-cli`, which reads the
//! function under its old name, and the time, the refusal of a link, and the folders made one level at a time were
//! held by no test that looked at what they say.

use crate::plain::{Remedy, sha256, utc_time};

/// Moved here from `sv-cli`'s `bundle.rs`, where it held this function from another crate.
#[test]
fn sha256_matches_the_published_test_vectors() {
    assert_eq!(
        sha256(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    // Exactly one block of message plus the padding spilling into a second block.
    assert_eq!(
        sha256(&[b'a'; 64]),
        "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"
    );
    assert_eq!(
        sha256(&[b'a'; 1_000_000]),
        "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
    );
}

#[test]
fn a_time_is_written_as_the_calendar_has_it() {
    // Each is a count of seconds worked out apart from this code, with Python's `calendar.timegm`. The days are the
    // ones the arithmetic turns on: the first and last of a year, the last of February in a leap year and out of
    // one, the first of March, and the turn of a century that is not a leap year (2100) and of one that is (2000,
    // 2400).
    for (seconds, written) in [
        (0, "1970-01-01T00:00:00Z"),
        (86_399, "1970-01-01T23:59:59Z"),
        (34_128_000, "1971-01-31T00:00:00Z"),
        (5_097_600, "1970-03-01T00:00:00Z"),
        (946_684_799, "1999-12-31T23:59:59Z"),
        (946_684_800, "2000-01-01T00:00:00Z"),
        (951_827_696, "2000-02-29T12:34:56Z"),
        (951_868_800, "2000-03-01T00:00:00Z"),
        (1_677_628_799, "2023-02-28T23:59:59Z"),
        (1_696_118_400, "2023-10-01T00:00:00Z"),
        (1_701_426_030, "2023-12-01T10:20:30Z"),
        (1_709_164_800, "2024-02-29T00:00:00Z"),
        (1_790_517_789, "2026-09-27T14:03:09Z"),
        (1_798_761_599, "2026-12-31T23:59:59Z"),
        (1_798_761_600, "2027-01-01T00:00:00Z"),
        (4_107_542_399, "2100-02-28T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
        (13_574_566_923, "2400-02-29T01:02:03Z"),
    ] {
        assert_eq!(utc_time(seconds), written, "{seconds}");
    }
}

#[test]
fn every_day_follows_the_one_before_it_for_five_hundred_years() {
    // Not one date looked up but the whole run of them: each day's date is the next one after the day before's, by
    // a calendar written out here the long way.
    let days_in = |year: u64, month: u64| match month {
        4 | 6 | 9 | 11 => 30,
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => {
            29
        }
        2 => 28,
        _ => 31,
    };
    let (mut year, mut month, mut day) = (1970, 1, 1);
    for n in 0..(500 * 366) {
        assert_eq!(
            utc_time(n * 86_400 + 3_661),
            format!("{year:04}-{month:02}-{day:02}T01:01:01Z"),
            "day {n}"
        );
        day += 1;
        if day > days_in(year, month) {
            day = 1;
            month += 1;
        }
        if month > 12 {
            month = 1;
            year += 1;
        }
    }
    // The setup: the walk reached past 2400, so every kind of century was crossed.
    assert!(year > 2400, "{year}");
}

#[test]
fn a_remedy_reads_as_what_went_wrong_and_then_what_to_do() {
    let error = Remedy::error("The file is gone.", "Run `sv check` again.");
    assert_eq!(error.to_string(), "The file is gone. Run `sv check` again.");
    let remedy = error.downcast_ref::<Remedy>().unwrap();
    assert_eq!(remedy.problem, "The file is gone.");
    assert_eq!(remedy.next.concat(), "Run `sv check` again.");
}

/// A link is made the Unix way, so these run where there is one.
#[cfg(unix)]
mod links {
    use crate::plain::{create_below, refuse_link};

    fn scratch(name: &str) -> sv_frameworks::scratch::Scratch {
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "av-plain-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_link_is_refused_and_a_file_a_folder_and_a_missing_path_are_not() {
        let dir = scratch("refuse-link");
        let file = dir.join("real.txt");
        std::fs::write(&file, "text").unwrap();
        let to_file = dir.join("to-file");
        let to_folder = dir.join("to-folder");
        let to_nothing = dir.join("to-nothing");
        std::os::unix::fs::symlink(&file, &to_file).unwrap();
        std::os::unix::fs::symlink(&*dir, &to_folder).unwrap();
        std::os::unix::fs::symlink(dir.join("not-there"), &to_nothing).unwrap();

        for link in [&to_file, &to_folder, &to_nothing] {
            // The setup: it is a link.
            assert!(
                std::fs::symlink_metadata(link)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            let refused = refuse_link(link, "Name the file itself.").unwrap_err();
            let said = refused.to_string();
            assert!(said.contains("is a link to somewhere else"), "{said}");
            assert!(said.contains(&link.display().to_string()), "{said}");
            assert!(said.ends_with("Name the file itself."), "{said}");
        }
        for plain in [&file, &dir.to_path_buf(), &dir.join("not-there")] {
            refuse_link(plain, "Name the file itself.").unwrap();
        }
    }

    #[test]
    fn a_level_that_is_a_link_is_refused_as_a_link_and_what_was_made_is_taken_away() {
        let dir = scratch("create-below");
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        let base = dir.join("base");
        std::fs::create_dir_all(base.join("kept")).unwrap();
        // `kept/other/link/deeper`: `kept` and `other` are there, and `link` leads out to a real folder.
        std::fs::create_dir(base.join("kept/other")).unwrap();
        std::os::unix::fs::symlink(&elsewhere, base.join("kept/other/link")).unwrap();

        // Refused at the link, by name, though the link leads to a folder.
        let refused = create_below(&base, std::path::Path::new("kept/other/link/deeper"))
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains("is a link to somewhere else, so nothing is written through it"),
            "{refused}"
        );
        assert!(refused.contains("kept/other/link"), "{refused}");
        assert!(
            !elsewhere.join("deeper").exists(),
            "written through the link"
        );

        // A level that is a file is refused in other words.
        std::fs::write(base.join("kept/a-file"), "text").unwrap();
        let refused = create_below(&base, std::path::Path::new("kept/a-file/deeper"))
            .unwrap_err()
            .to_string();
        assert!(refused.contains("is not a folder"), "{refused}");

        // Made part way and then stopped, here by a name too long for any folder: the folders it made are taken away,
        // and the ones that were there stay.
        let too_long = "x".repeat(5_000);
        let stopped =
            create_below(&base, &std::path::Path::new("fresh/one").join(&too_long)).unwrap_err();
        assert!(
            format!("{stopped:#}").contains("cannot be created"),
            "{stopped:#}"
        );
        assert!(!base.join("fresh").exists(), "left behind");
        assert!(base.join("kept").is_dir());

        // And with nothing in the way, each level is made, topmost first.
        let (here, made) = create_below(&base, std::path::Path::new("kept/a/b")).unwrap();
        assert_eq!(here, base.join("kept/a/b"));
        assert_eq!(made, [base.join("kept/a"), base.join("kept/a/b")]);
        assert!(here.is_dir());
    }
}
