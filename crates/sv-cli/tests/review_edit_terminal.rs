//! Fixing a typo in `sv review` at a real terminal (backlog 0992): the arrow keys move in the words already there, what
//! is signed is what the line then says, and the terminal is put back as it was, Ctrl-C included.
//!
//! Unix only, through Python's `pty`, as `review_terminal.rs` is; the keys alone are `review/editor_tests.rs`'s.
#![cfg(unix)]

const LINE: &str = "return redirect(request.args.get(\"next\"))";
const TYPO: &str = "The next= value is loked up in a fixed list of our own paths first.";

/// Runs `sv` on a terminal 60 columns wide, typing each of `typed` once `sv` waits at a question; then says how it ended
/// and whether the terminal shows what is typed, and reads it a line at a time, as before.
const PTY: &str = r#"
import fcntl, json, os, pty, select, signal, struct, subprocess, sys, termios, time
answers = json.loads(sys.argv[1])
main, child = pty.openpty()
fcntl.ioctl(child, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 60, 0, 0))
before = termios.tcgetattr(child)
p = subprocess.Popen(sys.argv[2:], stdin=child, stdout=child, stderr=child,
    # What starts a program can have it ignore Ctrl-C, as a shell does for one it puts in the background.
    preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_IGN if os.environ.get("IGNORED") else signal.SIG_DFL))
out = b""; last = started = time.monotonic()
while p.poll() is None and time.monotonic() - started < 60:
    if select.select([main], [], [], 0.1)[0]:
        try:
            out += os.read(main, 4096); last = time.monotonic()
        except OSError:
            break
    elif out and not out.endswith(b"\n") and time.monotonic() - last > 0.3:
        os.write(main, (answers.pop(0) if answers else "\x04").encode()); last = time.monotonic()
if p.poll() is None: p.kill()
# What is left to read. A closed terminal reads as ready with nothing in it (macOS) or as an error (Linux).
while select.select([main], [], [], 0.1)[0]:
    try:
        data = os.read(main, 4096)
    except OSError:
        break
    if not data:
        break
    out += data
print(out.decode(errors="replace"))
# `sv` is given no controlling terminal: when the program that has one ends, macOS closes it, and nothing can be asked.
# Shown as typed, a line at a time, with Ctrl-C heard. Not every flag: macOS sets one of its own (PENDIN) on the way back.
kept = termios.ECHO | termios.ICANON | termios.ISIG | termios.IEXTEN
after = termios.tcgetattr(child)[3]
print("ENDED", p.wait(), "SAME" if after & kept == before[3] & kept == kept else "CHANGED", hex(after), hex(before[3]))
"#;

/// What `sv review` said when `typed` was typed into it, about one finding whose reason has a typo; and stackvet.toml.
fn review(name: &str, typed: &[&str], ignored: bool) -> (String, String) {
    let dir = sv_frameworks::scratch::Scratch::new(format!(
        "sv-review-edit-{name}-{}",
        std::process::id()
    ));
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("app.py"), format!("def go():\n    {LINE}\n")).unwrap();
    let manifest = app.join("stackvet.toml");
    std::fs::write(
        &manifest,
        format!(
            "manifest-version = 1\n[app]\nname = \"E\"\n[stack]\nlanguages = [\"python\"]\n\n[[finding-review]]\n\
             rule = \"ast.open-redirect\"\nfile = \"app.py\"\nfingerprint = \"{}\"\nverdict = \"false-alarm\"\n\
             why = \"{TYPO}\"\nby = \"ai-tool\"\n",
            sv_check::review::named("ast.open-redirect", "app.py", LINE)
        ),
    )
    .unwrap();
    let mut all = vec!["none\n"];
    all.extend(typed);
    let run = sv_cli::test_support::sv_command("python3")
        .arg("-c")
        .arg(PTY)
        .arg(serde_json::to_string(&all).unwrap())
        .arg(env!("CARGO_BIN_EXE_sv"))
        .args(["review", "--no-report"])
        .arg(&app)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("TERM", "xterm-256color")
        .env("IGNORED", if ignored { "1" } else { "" })
        .env_remove(sv_check::signed::TRUSTED_VARIABLE)
        .output()
        .expect("python3 runs");
    let said = String::from_utf8_lossy(&run.stdout).into_owned();
    assert!(
        said.contains("A finding proposed as a false alarm"),
        "the setup: the finding was asked about: {said}\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    (said, std::fs::read_to_string(&manifest).unwrap())
}

#[test]
fn an_arrow_key_goes_back_to_the_typo_and_what_is_signed_is_what_the_line_says() {
    let back = "\x1b[D".repeat(TYPO.len() - TYPO.find("loked").unwrap() - 2);
    let (said, manifest) = review("typo", &["edit\n", &format!("{back}o\r"), "owner\n"], false);
    let right = TYPO.replace("loked", "looked");
    assert!(
        said.contains(&format!("The reason now: \"{right}\"")),
        "{said}"
    );
    assert!(
        manifest.contains(&format!("why = \"{right}\"")),
        "{manifest}"
    );
    assert!(
        manifest.contains("by = \"owner\"") && manifest.contains("seal = "),
        "{manifest}"
    );
    assert!(said.contains("ENDED 0 SAME"), "{said}");
}

#[test]
fn ctrl_c_while_editing_stops_signs_nothing_and_puts_the_terminal_back() {
    // Stopped by the signal, as Ctrl-C at any other question stops it; and stopped the same where `sv` was started with
    // the signal ignored, when it once went on to the next question.
    for (ignored, ended) in [(false, "ENDED -2 SAME"), (true, "ENDED 3 SAME")] {
        let (said, manifest) = review("stopped", &["edit\n", "more words\x03"], ignored);
        assert!(said.contains(ended), "{ignored}: {said}");
        assert!(!said.contains("One more question"), "{ignored}: {said}");
        assert!(
            manifest.contains(TYPO) && !manifest.contains("seal"),
            "{manifest}"
        );
    }
}
