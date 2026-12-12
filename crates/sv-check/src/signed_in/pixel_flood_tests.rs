//! V5.2.6, an image huge in pixels (ADR-161): asked only at level 3, credited in part when refused beside a real small
//! image and an ordinary file after it, a finding when taken, never credited when the app crashes on it, and not
//! assessed, with why, when `accepts` names no image `sv` can make or the upload limit is below the image's size.

use super::super::fake_app::*;
use super::super::images::{FLOOD_SIDE, flood, says, small};
use super::*;

fn route(accepts: Option<&[&str]>, max_bytes: u64) -> UsersSection {
    let mut u = users();
    u.upload = vec![UploadSection {
        path: "/upload".into(),
        field: "file".into(),
        form: [("csrf_token".to_owned(), "{csrf}".to_owned())].into(),
        serves_at: Some("/files/{name}".into()),
        max_bytes: Some(max_bytes),
        unpacks_archives: Some(Vec::new()),
        max_unpacked_bytes: None,
        max_files: None,
        accepts: accepts.map(|a| a.iter().map(|s| (*s).to_owned()).collect()),
    }];
    u
}

fn plain() -> UsersSection {
    route(None, UPLOAD_LIMIT as u64)
}

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == IMAGE_PIXEL_FLOOD.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&str> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == IMAGE_PIXEL_FLOOD.rule_id)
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
fn below_level_3_no_image_huge_in_pixels_is_sent_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let o = run_at_level(Flaws::default(), &plain(), level);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(
            !o.steps.iter().any(|s| s.contains("pixels")),
            "level {level}: {:?}",
            o.steps
        );
        // The setup: the other upload checks ran, so the route was there to be asked.
        assert!(
            o.steps
                .iter()
                .any(|s| s == "uploaded an ordinary GIF to /upload"),
            "level {level}: {:?}",
            o.steps
        );
    }
}

#[test]
fn at_level_3_an_app_that_refuses_the_image_is_credited_in_part() {
    let o = run_at_level(Flaws::default(), &plain(), 3);
    assert_eq!(
        credits(&o),
        vec![
            "a GIF whose header says 30000 by 30000 pixels, refused where a real small GIF and an ordinary file after \
             it were accepted"
        ],
        "{:?}",
        unassessed(&o)
    );
    assert!(found(&o).is_empty() && unassessed(&o).is_empty());
    assert!(credited_in_part(&o, IMAGE_PIXEL_FLOOD.rule_id));
    for step in [
        "uploaded a real small GIF, one pixel each way, to /upload",
        "sent a GIF whose header says 30000 by 30000 pixels: refused",
    ] {
        assert!(o.steps.iter().any(|s| s == step), "{step}: {:?}", o.steps);
    }
}

#[test]
fn at_level_3_an_app_that_takes_the_image_has_a_finding() {
    let o = run_at_level(
        Flaws {
            pixel_flood_ok: true,
            ..Flaws::default()
        },
        &plain(),
        3,
    );
    let f = found(&o);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].contains("whose header says 30000 by 30000 pixels"),
        "{f:?}"
    );
    assert!(
        f[0].contains("larger in pixels than the most the app allows"),
        "{f:?}"
    );
    assert!(credits(&o).is_empty());
}

#[test]
fn an_app_that_crashes_on_the_image_is_neither_credited_nor_found_at_fault() {
    let o = run_at_level(
        Flaws {
            pixel_flood_crashes: true,
            ..Flaws::default()
        },
        &plain(),
        3,
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
    assert!(found(&o).is_empty());
    let u = unassessed(&o);
    assert!(
        u.iter().any(|w| w.contains("crashed or did not answer")),
        "{u:?}"
    );
}

#[test]
fn the_image_is_the_first_on_accepts_that_sv_can_make() {
    for (accepts, short) in [
        (&["html", "png", "gif"][..], "PNG image"),
        (&[".JPEG", "gif"][..], "JPEG image"),
        (&["image/*"][..], "GIF"),
    ] {
        let o = run_at_level(
            Flaws::default(),
            &route(Some(accepts), UPLOAD_LIMIT as u64),
            3,
        );
        let step = format!("uploaded a real small {short}, one pixel each way, to /upload");
        assert!(o.steps.contains(&step), "{accepts:?}: {:?}", o.steps);
        assert_eq!(credits(&o).len(), 1, "{accepts:?}: {:?}", unassessed(&o));
        assert!(credits(&o)[0].starts_with(&format!("a {short} whose header")));
    }
}

#[test]
fn accepts_naming_no_image_leaves_it_not_assessed_and_says_why() {
    let o = run_at_level(
        Flaws::default(),
        &route(Some(&["html", "pdf"]), UPLOAD_LIMIT as u64),
        3,
    );
    let u = unassessed(&o);
    assert!(
        u.iter().any(|w| w.contains("names no GIF, PNG, or JPEG")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        !o.steps.iter().any(|s| s.contains("pixels")),
        "{:?}",
        o.steps
    );
}

#[test]
fn an_upload_limit_below_the_image_leaves_it_not_assessed_and_sends_nothing() {
    let most = flood("gif").unwrap().len() as u64 - 1;
    let o = run_at_level(Flaws::default(), &route(None, most), 3);
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|w| w.contains(&format!("more than the {most} stackvet.toml says"))),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        !o.steps.iter().any(|s| s.contains("pixels")),
        "{:?}",
        o.steps
    );
}

#[test]
fn a_refusal_that_was_a_full_quota_is_not_credited() {
    let fresh = |quota: Option<usize>| {
        let mut app = FakeApp::new(Flaws::default());
        app.upload_quota = quota;
        app
    };
    // The setup: a correct app is credited when nothing fills it, and at level 2, where this check does not run, it
    // holds the files every other check left.
    let mut app = fresh(None);
    assert_eq!(credits(&run_app_at_level(&mut app, &plain(), 3)).len(), 1);
    let mut app = fresh(None);
    run_app_at_level(&mut app, &plain(), 2);
    let before = app.uploads.len();
    // Room for one file more, this check's small image: the huge one is refused, and so is the ordinary file after it.
    let mut app = fresh(Some(before + 1));
    let o = run_app_at_level(&mut app, &plain(), 3);
    assert!(
        o.steps
            .iter()
            .any(|s| s == "uploaded a real small GIF, one pixel each way, to /upload"),
        "the setup: this check's small image was taken: {:?}",
        o.steps
    );
    assert!(credits(&o).is_empty(), "{:?}", credits(&o));
    let u = unassessed(&o);
    assert!(
        u.iter().any(|w| w.contains("but so was an ordinary GIF")),
        "{u:?}"
    );
}

#[test]
fn each_image_says_the_size_it_is_built_to_and_the_stand_ins_say_none() {
    for ext in ["gif", "png", "jpg"] {
        let one = small(ext).unwrap();
        let huge = flood(ext).unwrap();
        assert_eq!(says(&one), Some((1, 1)), "{ext}");
        let side = u32::from(FLOOD_SIDE);
        assert_eq!(says(&huge), Some((side, side)), "{ext}");
        assert!(huge.len() < 1200, "{ext}: {} bytes", huge.len());
    }
    // The stand-ins are an image's opening bytes and then text, which the stand-in app must not read as a size, or it
    // would refuse every other upload check's file.
    for accepts in [["gif"], ["png"], ["jpg"]] {
        let accepts: Vec<String> = accepts.iter().map(|s| (*s).to_owned()).collect();
        let kind = super::super::uploads::kind::chosen(Some(&accepts)).unwrap();
        for marker in ["sv-probe-ordinary-file", "upload-pixels", "\u{ff}\u{c0}"] {
            assert_eq!(says(&kind.file(marker)), None, "{} {marker}", kind.ext);
        }
    }
}

#[test]
fn the_images_are_laid_out_as_their_kinds_say() {
    // A PNG's chunks each carry the CRC-32 of their type and data, and its data stream the Adler-32 of what it holds.
    for png in [small("png").unwrap(), flood("png").unwrap()] {
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < png.len() {
            let len = u32::from_be_bytes(png[at..at + 4].try_into().unwrap()) as usize;
            let typed = &png[at + 4..at + 8 + len];
            let crc = u32::from_be_bytes(png[at + 8 + len..at + 12 + len].try_into().unwrap());
            assert_eq!(super::super::archives::crc32(typed), crc);
            kinds.push(String::from_utf8_lossy(&typed[..4]).into_owned());
            at += 12 + len;
        }
        assert_eq!(kinds, ["IHDR", "IDAT", "IEND"]);
    }
    // A GIF ends with its trailer, after an empty block; a JPEG starts and ends with its own markers.
    for gif in [small("gif").unwrap(), flood("gif").unwrap()] {
        assert!(gif.ends_with(&[0, b';']));
    }
    for jpeg in [small("jpg").unwrap(), flood("jpg").unwrap()] {
        assert!(jpeg.starts_with(&[0xff, 0xd8, 0xff, 0xe0]) && jpeg.ends_with(&[0xff, 0xd9]));
    }
}

#[test]
fn an_app_that_refuses_even_the_small_image_is_not_assessed_not_credited() {
    // An app that takes only HTML pages, whose `accepts` names a GIF after them: the ordinary file is a page, which it
    // takes, and the image is a GIF, which it refuses whatever its size.
    let o = run_at_level(
        Flaws {
            only_html_pages: true,
            ..Flaws::default()
        },
        &route(Some(&["html", "gif"]), UPLOAD_LIMIT as u64),
        3,
    );
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|w| w.starts_with("A real small GIF, one pixel each way, was not accepted")),
        "{u:?}"
    );
    assert!(
        credits(&o).is_empty() && found(&o).is_empty(),
        "{:?}",
        credits(&o)
    );
    // The setup: the ordinary file of the other upload checks, a page, was taken.
    assert!(
        o.steps
            .iter()
            .any(|s| s == "uploaded an ordinary HTML page to /upload"),
        "{:?}",
        o.steps
    );
}
