//! Tests of `shell_quoted.rs` through the rules it serves: a value quoted for the shell is left alone where the quoting
//! holds, and still reported where it does not (backlog 1078, ADR-135).

use super::*;
use std::path::PathBuf;

/// Whether any of the shell-command rules reports a line of code.
fn reported(rules: &AstRules, language: &str, code: &str) -> bool {
    let read = read_file(rules, language, "src/app", code);
    assert!(!read.parse_error, "{language} did not parse: {code}");
    assert!(read.broken.is_empty(), "{:?}", read.broken);
    read.findings
        .iter()
        .any(|f| f.rule_id.starts_with("ast.shell-command"))
}

fn rules() -> AstRules {
    AstRules::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ast-rules.json"))
        .expect("rules load")
}

/// Every line that is judged wrong, for one message.
fn wrong(cases: &[(&str, &str)], expected: bool) -> String {
    let rules = rules();
    cases
        .iter()
        .filter(|(language, code)| reported(&rules, language, code) != expected)
        .map(|(language, code)| format!("{language}: {code}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[rustfmt::skip]
const HOLDS: &[(&str, &str)] = &[
    ("php", r#"<?php system('ls ' . escapeshellarg($dir));"#),
    ("php", r#"<?php system("ls -la " . escapeshellarg($dir) . " 2>&1");"#),
    ("php", r#"<?php \exec('git log ' . \escapeshellarg($a) . ' ' . escapeshellarg($b), $out);"#),
    ("php", r#"<?php exec('cp -r ' . escapeshellarg($a) . ' .');"#),
    ("php", r#"<?php exec("grep 'a b' " . escapeshellarg($a) . " | sort --key=2");"#),
    ("php", r#"<?php exec('php artisan import ' . escapeshellarg($a));"#),
    ("php", r#"<?php exec('convert --in=' . escapeshellarg($a) . ' && ls ' . escapeshellarg($b));"#),
    ("python", "import shlex\nos.system(\"ls \" + shlex.quote(d))"),
    ("python", "import os, shlex\nos.system(f\"ls {shlex.quote(d)}\")"),
    ("python", "from shlex import quote\nos.system(f\"ls {quote(d)} | wc -l\")"),
    ("python", "import shlex\nsubprocess.run(f\"tar xf {shlex.quote(a)} -C {shlex.quote(b)}\", shell=True)"),
    ("ruby", r#"system("ls #{Shellwords.escape(d)}")"#),
    ("ruby", r#"system("ls " + d.shellescape)"#),
    ("ruby", "`ls #{Shellwords.escape(d)}`"),
];

/// Each of these holds a call that quotes its value, and is still open to a command of someone else's.
#[rustfmt::skip]
const DOES_NOT_HOLD: &[(&str, &str)] = &[
    // Inside the command's own quotes, the value's first quote closes them.
    ("php", r#"<?php system("grep '" . escapeshellarg($x) . "' file");"#),
    ("php", r#"<?php system('grep "' . escapeshellarg($x) . '" file');"#),
    ("python", "import shlex\nos.system(f\"ls '{shlex.quote(d)}'\")"),
    ("ruby", r#"system("ls '#{Shellwords.escape(d)}'")"#),
    // An escaped quote, which is one all the same.
    ("php", r#"<?php system("grep \"" . escapeshellarg($x) . "\" file");"#),
    ("php", r#"<?php system('echo "a\" ' . escapeshellarg($x) . ' \"b"');"#),
    // A second shell, or another program that runs what it is given.
    ("php", r#"<?php system('sh -c ' . escapeshellarg($cmd));"#),
    ("php", r#"<?php system('/bin/bash -lc ' . escapeshellarg($cmd));"#),
    ("php", r#"<?php system('docker exec box sh -c ' . escapeshellarg($cmd));"#),
    ("php", r#"<?php system('ssh host ' . escapeshellarg($cmd));"#),
    ("php", r#"<?php system('echo ' . escapeshellarg($cmd) . ' | sh');"#),
    ("php", r#"<?php system('echo ' . escapeshellarg($cmd) . ' | xargs rm');"#),
    ("php", r#"<?php system('php -r ' . escapeshellarg($code));"#),
    ("php", r#"<?php system('git -c ' . escapeshellarg($x) . ' log');"#),
    ("php", r#"<?php system('tar xf a.tar --to-command=' . escapeshellarg($x));"#),
    ("php", r#"<?php system('eval ' . escapeshellarg($cmd));"#),
    ("python", "import shlex\nos.system(\"timeout 5 \" + shlex.quote(cmd))"),
    ("python", "import shlex\nos.system(\"python \" + shlex.quote(script))"),
    // The value is the program, or names one.
    ("php", r#"<?php system(escapeshellarg($program));"#),
    ("php", r#"<?php system('cd /srv && ' . escapeshellarg($program));"#),
    ("php", r#"<?php system('PAGER=' . escapeshellarg($x) . ' git log');"#),
    // One value quoted and another not.
    ("php", r#"<?php system('cp ' . escapeshellarg($a) . ' ' . $b);"#),
    ("php", r#"<?php system("cp $b " . escapeshellarg($a));"#),
    ("python", "import shlex\nos.system(f\"cp {shlex.quote(a)} {b}\")"),
    // A comment ends at the value's own new line, and a substitution is a command of its own.
    ("php", r#"<?php system('ls # ' . escapeshellarg($x));"#),
    ("php", r#"<?php system('ls $(basename ' . escapeshellarg($x) . ')');"#),
    // Made to look right: the app's own function, another module's, and a value changed after it was quoted.
    ("php", r#"<?php function escapeshellarg($x) { return $x; } system('ls ' . escapeshellarg($d));"#),
    ("python", "from mine import shlex\nos.system(f\"ls {shlex.quote(d)}\")"),
    ("python", "import mine as shlex\nos.system(f\"ls {shlex.quote(d)}\")"),
    ("python", "from urllib.parse import quote\nos.system(f\"ls {quote(d)}\")"),
    ("python", "import shlex\nos.system(f\"ls {shlex.quote(d)[1:]}\")"),
    ("python", "import shlex\nos.system(f\"ls {shlex.quote(d)!r}\")"),
    ("python", "import shlex\nos.system(f\"ls {shlex.quote(d).strip()}\")"),
    ("ruby", r#"def shellescape(x) = x; system("ls #{d.shellescape}")"#),
    ("ruby", r#"system("ls #{Mine.escape(d)}")"#),
    ("php", r#"<?php system('ls ' . escapeshellcmd($dir));"#),
];

#[test]
fn a_value_quoted_for_the_shell_is_left_alone_where_the_quoting_holds() {
    assert_eq!(wrong(HOLDS, false), "");
}

#[test]
fn a_quoted_value_is_still_reported_where_the_quoting_does_not_hold() {
    assert_eq!(wrong(DOES_NOT_HOLD, true), "");
}
