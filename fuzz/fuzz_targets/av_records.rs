//! What `av` reads of an AI coding tool's work: its own account of a session, the hook's record, the messages to and
//! from its tools' servers, the commands it ran, and the sentences it wrote.
#![no_main]

use av_record::{
    build_loop, claims, hook_record, passthrough, prose, proxy_seen, tool_behavior, transcript,
};
use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use sv_check::secrets::SecretRules;
use sv_fuzz::{App, deep};

static APP: LazyLock<App> = LazyLock::new(|| App::new("av", &[]));
static RULES: LazyLock<SecretRules> =
    LazyLock::new(|| SecretRules::load(&sv_cli::secret_rules_path()).unwrap());

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let text = text.to_owned();
        deep(move || {
            APP.with("session.jsonl", &text, |app| {
                let record = app.join("session.jsonl");
                let _ = transcript::read_with_marks(&record, app, &RULES);
                let _ = transcript::read_helper(&record, app, &RULES, "a1");
                let _ = proxy_seen::read(&record, None);
                let _ = hook_record::read(&record, None);
                let _ = claims::record_at(&record);
            });
            let _ = build_loop::summarize(text.as_bytes());
            let _ = build_loop::check_chain(text.as_bytes());
            let _ = passthrough::answered_in(&text);
            for line in text.lines() {
                let _ = passthrough::calls_in(line.as_bytes(), &RULES);
                let _ = passthrough::answers_in(line.as_bytes());
            }
            let _ = hook_record::Runs::of_command(&text);
            let _ = hook_record::TestRun::of_command(&text);
            let _ = hook_record::hides_tests_result(&text);
            let _ = hook_record::hides_git_result(&text, "push");
            let _ = tool_behavior::risky(&text);
            let _ = tool_behavior::installed(&text);
            let _ = claims::find(&text);
            let _ = prose::cut_keys(&RULES, &text);
        });
    }
});
