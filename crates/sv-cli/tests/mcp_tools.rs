//! `sv mcp --tools`: the outside tools, run by the server only because the person started it that way (backlog 0896,
//! ADR-182). The real server is started with a stand-in for Semgrep, which leaves a mark each time it runs.
#![cfg(unix)]

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// A folder holding an app, a folder of rules, and a stand-in for Semgrep that runs `extra` before it answers.
struct Bench {
    dir: sv_frameworks::scratch::Scratch,
}

impl Bench {
    fn new(test: &str, extra: &str) -> Self {
        let dir = sv_frameworks::scratch::Scratch::unmade(format!(
            "sv-mcp-tools-{test}-{}",
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        for made in ["code/app", "bin", "rules", "home"] {
            std::fs::create_dir_all(dir.join(made)).unwrap();
        }
        std::fs::write(dir.join("code/app/app.py"), "print(1)\n").unwrap();
        std::fs::write(
            dir.join("code/app/stackvet.toml"),
            "[app]\nname = \"small\"\ndescription = \"a small app\"\n",
        )
        .unwrap();
        for pack in ["default", "security-audit", "ai-best-practices"] {
            std::fs::write(dir.join(format!("rules/p-{pack}.yml")), "rules: []\n").unwrap();
        }
        let mark = dir.join("ran").display().to_string();
        sv_check::test_support::executable(
            &dir.join("bin/semgrep"),
            &format!(
                r#"#!/bin/sh
if [ "$1" = --version ]; then echo "1.0.0"; exit 0; fi
echo "$*" >> "{mark}"
{extra}
while [ $# -gt 0 ]; do case "$1" in --output) out="$2";; --json-output=*) scanned="${{1#--json-output=}}";; esac; shift; done
printf '{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"Semgrep","rules":[]}}}},"results":[]}}]}}' > "$out"
printf '{{"paths":{{"scanned":["app.py"]}}}}' > "$scanned"
"#
            ),
        );
        Self { dir }
    }

    fn start(&self, options: &[&str]) -> Session {
        let path = format!("{}:/usr/bin:/bin", self.dir.join("bin").display());
        let mut child = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
            .args(["mcp", "--root"])
            .arg(self.dir.join("code"))
            .args(options)
            .env("PATH", path)
            .env("HOME", self.dir.join("home"))
            .env("SV_BUILD_LOOP_RECORD", "off")
            .env("SV_SEMGREP_RULES", self.dir.join("rules"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let answers = BufReader::new(child.stdout.take().unwrap());
        Session { child, answers }
    }

    /// The arguments of each time the stand-in ran.
    fn ran(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("ran"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

struct Session {
    child: Child,
    answers: BufReader<std::process::ChildStdout>,
}

impl Session {
    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let ask = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":tool,"arguments":arguments}});
        writeln!(self.child.stdin.as_mut().unwrap(), "{ask}").unwrap();
        let mut line = String::new();
        self.answers.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    }

    /// Everything the check answers, as text.
    fn check(&mut self) -> String {
        let answer = self.call("stackvet_check", json!({"path":"app","section":"all"}));
        assert_eq!(answer["isError"], false, "{answer}");
        answer["content"][0]["text"].as_str().unwrap().to_owned()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

#[test]
fn the_tools_run_only_when_the_person_started_the_server_with_them() {
    let bench = Bench::new("asked", "");
    let mut without = bench.start(&[]);
    let said = without.check();
    assert!(
        said.contains("only when the person starts it with `--tools`"),
        "{said}"
    );
    // A model asking for them, in any of the ways it might, does not get them.
    for asked in [
        json!({"path":"app","tools":true}),
        json!({"path":"app","run_tools":true}),
        json!({"path":"app","options":["--tools"]}),
        json!({"path":"app --tools"}),
    ] {
        without.call("stackvet_check", asked);
    }
    assert_eq!(bench.ran(), Vec::<String>::new());

    let mut with = bench.start(&["--tools"]);
    let said = with.check();
    assert_eq!(bench.ran().len(), 1, "{said}");
    assert!(!said.contains("only when the person starts it"), "{said}");
    // Its rules came from the person's folder, so nothing it was given names a set to fetch.
    assert!(!bench.ran()[0].contains("p/default"), "{:?}", bench.ran());
    let answer = with.call("stackvet_write_report", json!({"path":"app"}));
    assert_eq!(answer["isError"], false, "{answer}");
    let page = not_examined(bench.dir.join("code/app"));
    assert!(
        page.contains("Its rules were read from files downloaded beforehand: `p-ai-best-practices.yml` (last changed "),
        "{page}"
    );
}

/// The written report's page about the outside tools.
fn not_examined(app: PathBuf) -> String {
    let mut folders = vec![app];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.ends_with("not-examined.md") {
                return std::fs::read_to_string(path).unwrap();
            }
        }
    }
    panic!("no not-examined.md was written");
}

#[test]
fn a_tool_too_slow_for_the_check_costs_its_own_answer_and_not_the_rest() {
    let bench = Bench::new("slow", "sleep 60");
    let mut session = bench.start(&["--tools", "--time-limit", "10"]);
    // `check` holds that the report came inside the server's own 10 seconds: past them the answer is an error. The
    // clock here only says that nobody waited out the tool's 60, so a busy computer has room (backlog 1030).
    let began = Instant::now();
    let said = session.check();
    assert!(
        began.elapsed() < Duration::from_secs(40),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(bench.ran().len(), 1, "the setup: it was started");
    assert!(
        said.contains("all that was left of the time this check has"),
        "{said}"
    );
    assert!(said.contains("NOT EXAMINED"), "{said}");
}

/// Asks the server to stop, politely, and waits for it to have.
fn ends_when_asked(session: &mut Session) {
    // SAFETY: `kill` sends a signal to the child this test started, which it has not waited for yet.
    unsafe { libc::kill(session.child.id().cast_signed(), libc::SIGTERM) };
    let asked = Instant::now();
    while session.child.try_wait().unwrap().is_none() {
        assert!(
            asked.elapsed() < Duration::from_secs(10),
            "it is still running"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn a_server_that_has_run_a_tool_still_ends_when_asked_to() {
    let bench = Bench::new("ends", "");
    let mut session = bench.start(&["--tools"]);
    session.check();
    assert_eq!(bench.ran().len(), 1, "the setup: a tool ran");
    ends_when_asked(&mut session);
}

#[test]
fn a_server_ended_while_a_tool_runs_takes_the_tool_with_it() {
    let bench = Bench::new("midway", "echo $$ > \"$0.pid\"; sleep 60");
    let mut session = bench.start(&["--tools"]);
    let ask = json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"stackvet_check","arguments":{"path":"app"}}});
    writeln!(session.child.stdin.as_mut().unwrap(), "{ask}").unwrap();
    let began = Instant::now();
    let tool: i32 = loop {
        let written = std::fs::read_to_string(bench.dir.join("bin/semgrep.pid"));
        if let Some(pid) = written.ok().and_then(|p| p.trim().parse().ok()) {
            break pid;
        }
        assert!(
            began.elapsed() < Duration::from_secs(30),
            "no tool was started"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    ends_when_asked(&mut session);
    // SAFETY: signal 0 sends nothing; it only says whether the process is there.
    let there = unsafe { libc::kill(tool, 0) } == 0;
    assert!(!there, "the tool runs on without the server");
}
