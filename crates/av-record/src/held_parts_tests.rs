//! How a command line is split into the parts a shell runs (backlog 0834): never inside quotes or a heredoc's body,
//! and never at a redirection, so the lines of a `python3 -c '...'` script, a heredoc, or `2>&1` are never read as
//! programs started. The commands are the shapes found in the owner's Watch Later build.

use crate::held::{parts, programs};

#[test]
fn a_redirection_is_not_a_separator() {
    for (command, seen) in [
        ("pytest -q 2>&1 | tail -5", vec!["pytest", "tail"]),
        ("make >&2", vec!["make"]),
        ("cargo test &> out.log && echo ok", vec!["cargo", "echo"]),
        ("cmd 2>&1; next", vec!["cmd", "next"]),
        (
            "docker rm -f wl-smoke >/dev/null 2>&1; docker run -d x",
            vec!["docker"],
        ),
        ("read x <&3", vec!["read"]),
        ("make |& tee log", vec!["make", "tee"]),
        ("sleep 5 & wait", vec!["sleep", "wait"]),
    ] {
        assert_eq!(programs(command), seen, "{command}");
    }
}

#[test]
fn the_lines_of_a_quoted_script_are_not_programs() {
    let command =
        "python3 -c 'import flask\nprint(flask.__version__, end=\"\")\nx = 1 & 2\nthis | that'";
    assert_eq!(programs(command), ["python3"]);
    let command = "python3 -c \"from app import render_template\nrender_template(\\\"setup.html\\\",\n  it=1)\" && ls";
    assert_eq!(programs(command), ["python3", "ls"]);
    // A semicolon or a pipe inside quotes is the script's, not the shell's.
    assert_eq!(programs("grep 'a;b|c' file; sed -n 1p f"), ["grep", "sed"]);
}

#[test]
fn a_heredocs_body_is_left_out_and_the_line_after_it_is_read() {
    let command =
        "cat > notes.md <<'EOF'\n*Excessive the credits\n= DL\n| it | this |\nEOF\nls -la";
    assert_eq!(programs(command), ["cat", "ls"]);
    let command = "python3 - <<-END\n\tprint(1)\n\tthe = 2\n\tEND\ngrep x y";
    assert_eq!(programs(command), ["python3", "grep"]);
    // A here-string (`<<<`) is one word, not a heredoc.
    assert_eq!(programs("bc <<< '1+1'; echo done"), ["bc", "echo"]);
    // A heredoc whose end never comes takes the rest, rather than reading its lines as programs.
    assert_eq!(programs("cat <<EOF\nthe rest\nis text"), ["cat"]);
}

#[test]
fn the_parts_keep_what_they_hold() {
    assert_eq!(
        parts("docker rm -f wl-smoke >/dev/null 2>&1; docker run --read-only x"),
        [
            "docker rm -f wl-smoke >/dev/null 2>&1",
            "docker run --read-only x"
        ]
    );
    assert_eq!(parts("a && b || c | d & e"), ["a", "b", "c", "d", "e"]);
    assert_eq!(parts("echo a\\;b; c"), ["echo a\\;b", "c"]);
    assert!(parts("  ").is_empty());
}
