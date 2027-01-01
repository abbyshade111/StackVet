//! `cv`'s readers given their own tests' files, damaged (backlog 0880): none crashes, and each comes to an end.

use sv_frameworks::damage::{self, Often::Times};

/// `cv check`'s whole reading, over folders of a test file's names and texts.
#[test]
fn no_damaged_file_crashes_cv() {
    let table = cv_rules::defaults::Table::load().unwrap();
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["cv-rules", "cv-cli"]);
    damage::folders_hold(&all, Times(6), &[], |folder| {
        let _ = std::hint::black_box(cv_rules::check(folder, &table));
    });
}

/// The YAML reader, and the walk of its tree, which `sv` and `cv` share.
#[test]
fn no_damaged_yaml_crashes_its_reader() {
    let all = damage::samples(env!("CARGO_MANIFEST_DIR"), &["cv-rules", "sv-yaml"]);
    damage::texts_hold(&all, Times(20), |text| {
        for one in sv_yaml::parse_documents(text).unwrap_or_default() {
            one.scalars(true, &mut Vec::new());
            one.scalars_at(&mut Vec::new());
        }
        std::hint::black_box(sv_yaml::parse_marking_aliases(text).is_ok());
    });
}
