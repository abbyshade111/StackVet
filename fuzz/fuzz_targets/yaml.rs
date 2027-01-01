//! YAML an app ships (Compose, Kubernetes, CI), which `sv` and `cv` read through one reader.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let text = text.to_owned();
        sv_fuzz::deep(move || {
            for one in sv_yaml::parse_documents(&text).unwrap_or_default() {
                one.scalars(true, &mut Vec::new());
                one.scalars_at(&mut Vec::new());
            }
            let _ = sv_yaml::parse_marking_aliases(&text);
        });
    }
});
