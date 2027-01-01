//! Writes the starting inputs of the targets that read an app's files: every text in the crates' own tests, under the
//! file name written beside it (`sv_frameworks::damage`, backlog 0880), into `fuzz/corpus/<target>/`, as `fuzz/seed.sh` does
//! for the others. `cargo +nightly run --manifest-path fuzz/Cargo.toml --example seed`, from any folder.

use std::path::Path;
use sv_frameworks::damage::{Samples, samples};
use sv_fuzz::{CV, SCAN, place_of};

fn main() {
    let here = env!("CARGO_MANIFEST_DIR");
    // `samples` is told where the crates are by the folder of one of them.
    let one = Path::new(here).join("../crates/sv-frameworks");
    let from = |crates: &[&str]| samples(&one.to_string_lossy(), crates);
    let languages =
        sv_check::ast::AstRules::load(&sv_cli::ast_rules_path()).expect("the rules are read");
    let languages: Vec<&str> = languages.languages().into_iter().collect();

    write("yaml", &from(&["cv-rules", "sv-yaml"]), &|_| {
        Some(Vec::new())
    });
    write("av_records", &from(&["av-record", "av-cli"]), &|_| {
        Some(Vec::new())
    });
    write("cv_files", &from(&["cv-rules", "cv-cli"]), &|name| {
        Some(vec![place_of(CV, name?)?])
    });
    write("scan_files", &from(&["sv-scan", "sv-check"]), &|name| {
        Some(vec![place_of(SCAN, name?)?])
    });
    write("code", &from(&["sv-check"]), &|name| {
        let (_, ending) = name?.rsplit_once('.')?;
        let language = sv_scan::ecosystems::language_of(ending)?;
        let place = languages.iter().position(|one| *one == language)?;
        Some(vec![u8::try_from(place).ok()?])
    });
}

/// Each text that `first` gives a first byte to, or none, in a file of its own.
fn write(target: &str, all: &[Samples], first: &dyn Fn(Option<&str>) -> Option<Vec<u8>>) {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("corpus")
        .join(target);
    std::fs::create_dir_all(&corpus).expect("the folder can be made");
    let mut count = 0;
    for one in all.iter().flat_map(|s| &s.texts) {
        if let Some(mut input) = first(one.name.as_deref()) {
            input.extend_from_slice(one.text.as_bytes());
            count += 1;
            std::fs::write(corpus.join(format!("sample-{count}")), input)
                .expect("it can be written");
        }
    }
    assert!(count > 50, "{target}: only {count} samples were found");
    println!("seeded: {count} samples for {target}");
}
