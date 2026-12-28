//! V14.2.8, a photo's location and camera (ADR-161): asked only at level 3, credited in part when a whole JPEG comes
//! back without them, a finding naming each that is still in it, and not assessed, with why, when the route takes no
//! JPEG, says nowhere uploads are served, refuses the photo, or serves back nothing, not a JPEG, or more than `sv`
//! keeps.

use super::super::fake_app::*;
use super::super::images::{LATITUDE, LONGITUDE, MAKE, MODEL, PLACE, with_metadata, without_exif};
use super::*;

fn route(accepts: Option<&[&str]>, serves_at: Option<&str>) -> UsersSection {
    let mut u = users();
    u.upload = vec![UploadSection {
        path: "/upload".into(),
        field: "file".into(),
        form: [("csrf_token".to_owned(), "{csrf}".to_owned())].into(),
        serves_at: serves_at.map(str::to_owned),
        max_bytes: Some(UPLOAD_LIMIT as u64),
        unpacks_archives: Some(Vec::new()),
        max_unpacked_bytes: None,
        max_files: None,
        accepts: accepts.map(|a| a.iter().map(|s| (*s).to_owned()).collect()),
    }];
    u
}

fn photos() -> UsersSection {
    route(Some(&["jpg"]), Some("/files/{name}"))
}

fn credits(o: &Outcome) -> Vec<&str> {
    o.verified
        .iter()
        .filter(|v| v.check_id == UPLOAD_METADATA.rule_id)
        .map(|v| v.scope.as_str())
        .collect()
}

fn found(o: &Outcome) -> Vec<&str> {
    o.findings
        .iter()
        .filter(|f| f.rule_id == UPLOAD_METADATA.rule_id)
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
fn below_level_3_no_photo_is_sent_and_nothing_is_said_of_it() {
    for level in [1, 2] {
        let o = run_at_level(Flaws::default(), &photos(), level);
        assert!(
            credits(&o).is_empty() && found(&o).is_empty() && unassessed(&o).is_empty(),
            "level {level}: {:?}",
            unassessed(&o)
        );
        assert!(
            !o.steps.iter().any(|s| s.contains("photo")),
            "level {level}: {:?}",
            o.steps
        );
        // The setup: the other upload checks ran, with a JPEG as their kind, so the route was there to be asked.
        assert!(
            o.steps
                .iter()
                .any(|s| s == "uploaded an ordinary JPEG image to /upload"),
            "level {level}: {:?}",
            o.steps
        );
    }
}

#[test]
fn at_level_3_an_app_that_removes_the_metadata_is_credited_in_part() {
    let o = run_at_level(Flaws::default(), &photos(), 3);
    assert_eq!(
        credits(&o),
        vec![
            "a JPEG photo's camera and the place it was taken, gone from what /files/sv-probe-metadata.jpg served \
             back after it was uploaded"
        ],
        "{:?}",
        unassessed(&o)
    );
    assert!(found(&o).is_empty() && unassessed(&o).is_empty());
    assert!(credited_in_part(&o, UPLOAD_METADATA.rule_id));
    assert!(
        o.steps.iter().any(|s| s
            == "fetched the photo back from /files/sv-probe-metadata.jpg: no camera and no place it was taken"),
        "{:?}",
        o.steps
    );
}

#[test]
fn at_level_3_an_app_that_keeps_the_metadata_has_a_finding_naming_each_kept() {
    let o = run_at_level(
        Flaws {
            metadata_kept: true,
            ..Flaws::default()
        },
        &photos(),
        3,
    );
    let f = found(&o);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(
        f[0].contains(
            "it still says the camera's make, the camera's model, the latitude, the longitude, and the place's name"
        ),
        "{f:?}"
    );
    assert!(
        f[0].contains("unless they agreed to it being kept"),
        "{f:?}"
    );
    assert!(credits(&o).is_empty());
}

#[test]
fn a_route_that_takes_no_jpeg_is_not_assessed_with_how_to_say_it_does() {
    for accepts in [None, Some(&["gif", "png"][..]), Some(&["image/*"][..])] {
        let o = run_at_level(Flaws::default(), &route(accepts, Some("/files/{name}")), 3);
        let u = unassessed(&o);
        assert!(
            u.iter().any(|w| w.contains("add `\"jpg\"` to `accepts`")),
            "{accepts:?}: {u:?}"
        );
        assert!(credits(&o).is_empty() && found(&o).is_empty());
        assert!(
            !o.steps.iter().any(|s| s.contains("photo")),
            "{:?}",
            o.steps
        );
    }
}

#[test]
fn a_route_that_says_nowhere_uploads_are_served_is_not_assessed_with_how_to_say_it() {
    let o = run_at_level(Flaws::default(), &route(Some(&["jpg"]), None), 3);
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|w| w.contains("Add `serves-at = \"/files/{name}\"`")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn a_photo_refused_is_not_assessed() {
    let o = run_at_level(
        Flaws {
            only_html_pages: true,
            ..Flaws::default()
        },
        &route(Some(&["html", "jpg"]), Some("/files/{name}")),
        3,
    );
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|w| w.starts_with("A JPEG photo carrying a made-up location was not accepted")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

#[test]
fn a_photo_not_found_where_uploads_are_said_to_be_served_is_not_assessed() {
    let o = run_at_level(
        Flaws::default(),
        &route(Some(&["jpg"]), Some("/elsewhere/{name}")),
        3,
    );
    let u = unassessed(&o);
    assert!(
        u.iter()
            .any(|w| w.contains("was not found where stackvet.toml says uploads are served")),
        "{u:?}"
    );
    assert!(credits(&o).is_empty() && found(&o).is_empty());
}

/// The fake app, with what it serves back for the photo replaced by `served`.
struct Serving {
    app: FakeApp,
    served: String,
}

impl Http for Serving {
    fn send(&mut self, r: &ProbeRequest) -> Option<ProbeResponse> {
        let answer = self.app.send(r)?;
        if r.id != "upload-metadata-served" {
            return Some(answer);
        }
        Some(ProbeResponse {
            body: self.served.clone(),
            ..answer
        })
    }
    fn send_together(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        self.app.send_together(rs)
    }
    fn send_in_turn(&mut self, rs: &[ProbeRequest]) -> Option<Vec<Option<ProbeResponse>>> {
        self.app.send_in_turn(rs)
    }
    fn mail(&mut self, to: &str, at_least: usize) -> Option<Vec<String>> {
        self.app.mail(to, at_least)
    }
    fn now(&mut self) -> u64 {
        self.app.now()
    }
    fn wait(&mut self, seconds: u64) {
        self.app.wait(seconds);
    }
}

fn run_serving(served: String) -> Outcome {
    let mut http = Serving {
        app: FakeApp::new(Flaws::default()),
        served,
    };
    let acc = accounts();
    for (account, admin) in [(&acc.a, false), (&acc.b, false)] {
        http.app
            .users
            .insert(account.user.clone(), (account.password.clone(), admin));
    }
    let admin = acc.admin.clone().unwrap();
    http.app.users.insert(admin.user, (admin.password, true));
    super::super::run_within(
        &mut http,
        &photos(),
        &acc,
        true,
        super::super::Terms {
            policy: &Default::default(),
            slow: false,
            level: 3,
            public_keys: &[],
        },
        &std::cell::Cell::new(0),
        None,
    )
}

#[test]
fn what_is_served_back_is_judged_only_when_it_is_a_whole_jpeg() {
    let stripped = String::from_utf8_lossy(&without_exif(&with_metadata()).unwrap()).into_owned();
    // The setup: the photo stripped, served through the wrapper, is credited, as from the app itself.
    assert_eq!(credits(&run_serving(stripped.clone())).len(), 1);
    // A page in its place: not a JPEG.
    let o = run_serving("<!doctype html><title>Your files</title>".to_owned());
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o).iter().any(|w| w.contains("was not a JPEG")),
        "{:?}",
        unassessed(&o)
    );
    // The stripped photo with more after it than `sv` keeps: metadata past the cut could not be seen.
    let o = run_serving(stripped + &"\u{fffd}".repeat(crate::probes::KEPT_CHARS));
    assert!(credits(&o).is_empty() && found(&o).is_empty());
    assert!(
        unassessed(&o)
            .iter()
            .any(|w| w.contains("longer than the part of an answer `sv` keeps")),
        "{:?}",
        unassessed(&o)
    );
}

#[test]
fn any_one_value_kept_is_a_finding_naming_it() {
    let stripped = String::from_utf8_lossy(&without_exif(&with_metadata()).unwrap()).into_owned();
    for (value, what) in [
        (MAKE.to_owned(), "the camera's make"),
        (MODEL.to_owned(), "the camera's model"),
        (
            String::from_utf8_lossy(LATITUDE).into_owned(),
            "the latitude",
        ),
        (
            String::from_utf8_lossy(LONGITUDE).into_owned(),
            "the longitude",
        ),
        (PLACE.to_owned(), "the place's name"),
    ] {
        let o = run_serving(format!("{stripped}{value}"));
        let f = found(&o);
        assert_eq!(f.len(), 1, "{what}: {f:?}");
        assert!(
            f[0].contains(&format!("it still says {what}.")),
            "{what}: {f:?}"
        );
        assert!(credits(&o).is_empty());
    }
}

#[test]
fn the_photo_carries_each_value_where_exif_puts_it_and_stripping_takes_all_of_them_out() {
    let photo = with_metadata();
    let text = String::from_utf8_lossy(&photo);
    for value in [MAKE, MODEL, PLACE] {
        assert!(text.contains(value), "{value}");
    }
    for value in [LATITUDE, LONGITUDE] {
        assert!(text.contains(std::str::from_utf8(value).unwrap()));
    }
    // Its Exif segment comes straight after the JFIF one, and says its own length.
    assert_eq!(&photo[20..22], &[0xff, 0xe1]);
    assert_eq!(&photo[24..30], b"Exif\0\0");
    let len = usize::from(u16::from_be_bytes([photo[22], photo[23]]));
    assert_eq!(&photo[22 + len..24 + len], &[0xff, 0xdb]);
    // Exif's TIFF: little-endian, its first directory naming the make, the model, and the location's directory.
    let tiff = &photo[30..];
    assert_eq!(&tiff[..4], b"II*\0");
    let tags: Vec<u16> = (0..3)
        .map(|i| u16::from_le_bytes([tiff[10 + 12 * i], tiff[11 + 12 * i]]))
        .collect();
    assert_eq!(tags, [0x010f, 0x0110, 0x8825]);
    let stripped = without_exif(&photo).unwrap();
    assert_eq!(stripped, super::super::images::small("jpg").unwrap());
    let text = String::from_utf8_lossy(&stripped);
    assert!(![MAKE, MODEL, PLACE].iter().any(|v| text.contains(v)));
    // A JPEG with no Exif, and the stand-in, are left alone.
    assert_eq!(without_exif(&stripped), None);
    assert_eq!(
        without_exif(b"\xff\xd8\xff\xe0sv-probe-ordinary-file\xff\xd9"),
        None
    );
}
