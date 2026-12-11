//! Backlog 0764 (ADR-145, Later, 10 December 2026): the Rust dynamic-code rule reads an embedded interpreter on a
//! receiver named for the engine, and a receiver named plainly `runtime` is deliberately not one of those names.
//! Measured on public Rust code: `runtime.eval(…)` is nearly always an interpreter, but `runtime.load(…)` is as often
//! an atomic counter, a swapped setting, a session store, or a model file, and the receiver pattern is matched
//! anywhere in the name, so `draining_active_runtime.load(Ordering::Relaxed)` would have read as code being run.

use super::*;
use std::path::PathBuf;

const RULE: &str = "ast.dynamic-code-execution";

fn rules() -> &'static AstRules {
    static RULES: OnceLock<AstRules> = OnceLock::new();
    RULES.get_or_init(|| {
        AstRules::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ast-rules.json"))
            .expect("rules load")
    })
}

/// Whether the rule reports `source`, read as Rust. A file the parser could not read fails the test rather than
/// reading as clean.
fn reported(source: &str) -> bool {
    let read = read_file(rules(), "rust", "src/lib.rs", source);
    assert!(!read.parse_error, "did not parse: {source}");
    assert!(
        read.broken.is_empty(),
        "a query did not compile: {:?}",
        read.broken
    );
    read.findings.iter().any(|f| f.rule_id == RULE)
}

/// The setup: the same call on a receiver the rule does name is reported, so one that is not reported was read and
/// passed over, not left unread.
#[test]
fn deno_s_runtime_named_js_runtime_is_read() {
    assert!(reported(
        "fn run(js_runtime: &mut JsRuntime, code: String) { js_runtime.execute_script(\"user.js\", code).unwrap(); }\n"
    ));
    assert!(reported(
        "fn run(js_runtime: &mut JsRuntime, path: &Path) { js_runtime.load(path).unwrap(); }\n"
    ));
}

#[test]
fn a_receiver_named_plainly_runtime_is_not_read() {
    for source in [
        // What widening would have caught that is not code being run.
        "fn n(draining_active_runtime: &AtomicU64) -> u64 { draining_active_runtime.load(Ordering::Relaxed) }\n",
        "async fn s(runtime: &Store, session_id: &str) { runtime.load(session_id).await.unwrap(); }\n",
        "fn m(runtime: &mut Model, path: &Path) { runtime.load(path).unwrap(); }\n",
        // And an interpreter under that name, which is the cost of the choice, said on ADR-145.
        "fn e(runtime: &mut Runtime, code: &str) { runtime.eval(code).unwrap(); }\n",
    ] {
        assert!(!reported(source), "reported: {source}");
    }
}
