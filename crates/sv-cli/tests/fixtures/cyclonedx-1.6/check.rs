//! Whether a list is right by CycloneDX 1.6's own schema, kept beside this file.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// What CycloneDX's schema says is wrong with `document`, as lines; empty when it is valid.
pub fn schema_errors(document: &Value) -> Vec<String> {
    let folder: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cyclonedx-1.6");
    let read = |name: &str| -> Value {
        serde_json::from_str(&std::fs::read_to_string(folder.join(name)).unwrap()).unwrap()
    };
    let at = |name: &str| format!("http://cyclonedx.org/schema/{name}");
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    // So that a time or a serial number not written as one is turned away.
    compiler.enable_format_assertions();
    for name in ["spdx.SNAPSHOT.schema.json", "jsf-0.82.SNAPSHOT.schema.json"] {
        compiler.add_resource(&at(name), read(name)).unwrap();
    }
    let main = at("bom-1.6.schema.json");
    compiler
        .add_resource(&main, read("bom-1.6.SNAPSHOT.schema.json"))
        .unwrap();
    let index = compiler
        .compile(&main, &mut schemas)
        .expect("the schema compiles");
    match schemas.validate(document, index) {
        Ok(()) => Vec::new(),
        Err(e) => format!("{e:#}").lines().map(str::to_owned).collect(),
    }
}
