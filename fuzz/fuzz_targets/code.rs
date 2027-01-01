//! An app's own code, in each language `sv` has rules for: the syntax tree readers, the routes, the sign-in settings,
//! and the search for keys. The first byte picks the language.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::LazyLock;
use sv_check::{ast, finding, route_guards, secrets, session_settings};
use sv_fuzz::deep;

static RULES: LazyLock<(ast::AstRules, secrets::SecretRules)> = LazyLock::new(|| {
    (
        ast::AstRules::load(&sv_cli::ast_rules_path()).unwrap(),
        secrets::SecretRules::load(&sv_cli::secret_rules_path()).unwrap(),
    )
});

fuzz_target!(|data: &[u8]| {
    let Some((first, text)) = data.split_first() else {
        return;
    };
    if let Ok(text) = std::str::from_utf8(text) {
        let (first, text) = (usize::from(*first), text.to_owned());
        deep(move || {
            let (code, keys) = &*RULES;
            let languages: Vec<&str> = code.languages().into_iter().collect();
            let language = languages[first % languages.len()];
            let _ = ast::read_file(code, language, "app/code", &text);
            let _ = route_guards::in_source(language, "app/code", &text);
            let _ = session_settings::in_source(language, "app/code", &text);
            let _ = finding::rust_test_lines(&text);
            let _ = secrets::scan_text(keys, "app/code", &text);
        });
    }
});
