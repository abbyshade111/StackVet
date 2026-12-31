//! Whether a command line is fixed text and values quoted for the shell, each standing where the quoting holds
//! (backlog 1078, ADR-135): PHP's `'ls ' . escapeshellarg($dir)`, Python's `f"ls {shlex.quote(d)}"`, and Ruby's
//! `"ls #{Shellwords.escape(d)}"`.
//!
//! A quoted value is one word to the shell that reads it, and only there. Inside quotes of the command's own, the
//! value's first quote closes them; and what a second shell reads was unquoted by the first. So the command is read
//! from its start, and anything not understood leaves it reported.

use super::fixed::has_interpolation;
use tree_sitter::Node;

/// Stands for a quoted value in the command's text. The text itself may not hold one.
const VALUE: char = '\0';

/// Programs that run what they are given: as a command, or as a script in a language that can run one. With one of
/// these anywhere in the command, a value quoted once may be read a second time.
const RUNS_ITS_ARGUMENTS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "dash",
    "ksh",
    "ash",
    "fish",
    "csh",
    "tcsh",
    "busybox",
    "cmd",
    "powershell",
    "pwsh",
    "eval",
    "exec",
    "source",
    "command",
    "builtin",
    "trap",
    "alias",
    "ssh",
    "su",
    "sudo",
    "doas",
    "runuser",
    "chroot",
    "xargs",
    "parallel",
    "watch",
    "find",
    "env",
    "nohup",
    "nice",
    "ionice",
    "timeout",
    "time",
    "setsid",
    "stdbuf",
    "script",
    "screen",
    "tmux",
    "at",
    "batch",
    "crontab",
    "awk",
    "gawk",
    "mawk",
    "nawk",
    "sed",
    "expect",
    "make",
    "nsenter",
    "unshare",
    "strace",
    "wsl",
    "start",
    "if",
    "then",
    "else",
    "elif",
    "while",
    "until",
    "do",
    "!",
];

/// Programs that take a script as an argument: safe with a fixed script, and not when the value is the script.
const TAKES_A_SCRIPT: &[&str] = &[
    "python", "python2", "python3", "ruby", "php", "node", "perl", "lua", "java", "npx", "npm",
    "docker", "podman", "kubectl",
];

/// Whether every value put into this command is quoted for the shell, and stands where that holds.
pub(super) fn quoted_for_the_shell(node: Node, source: &[u8], language: &str) -> bool {
    let mut command = String::new();
    pieces(node, source, language, &mut command).is_some()
        && command.contains(VALUE)
        && quoting_holds(&command)
}

/// Adds the text of a command to `command`, with `VALUE` for each quoted value; `None` for anything else.
fn pieces(node: Node, source: &[u8], language: &str, command: &mut String) -> Option<()> {
    let named = |n: Node| {
        let mut cursor = n.walk();
        n.named_children(&mut cursor)
            .filter(|c| c.kind() != "comment")
            .map(|c| c.id())
            .collect::<Vec<_>>()
    };
    let each = |n: Node, command: &mut String| {
        let wanted = named(n);
        let mut cursor = n.walk();
        n.named_children(&mut cursor)
            .filter(|c| wanted.contains(&c.id()))
            .try_for_each(|c| pieces(c, source, language, command))
    };
    match node.kind() {
        "binary_expression" | "binary_operator" | "binary" => {
            let operator = node.child_by_field_name("operator")?;
            if !matches!(operator.utf8_text(source).ok()?, "+" | ".") {
                return None;
            }
            pieces(node.child_by_field_name("left")?, source, language, command)?;
            pieces(
                node.child_by_field_name("right")?,
                source,
                language,
                command,
            )
        }
        "parenthesized_expression" | "parenthesized_statements" | "concatenated_string" => {
            each(node, command)
        }
        "string" | "encapsed_string" | "subshell" => {
            // The first part is the opening quote, with any prefix, and the last is the closing one.
            let last = node.child_count().checked_sub(1)?;
            let (open, close) = (node.child(0)?, node.child(last)?);
            if open.id() == close.id() {
                return None;
            }
            let mut at = open.end_byte();
            let mut cursor = node.walk();
            let filled: Vec<Node> = node
                .named_children(&mut cursor)
                .filter(|c| c.kind() == "interpolation")
                .collect();
            if filled.is_empty() && has_interpolation(node, source) {
                return None;
            }
            for part in filled {
                fixed_text(source, at, part.start_byte(), command)?;
                let mut inside = part.walk();
                let values: Vec<Node> = part.named_children(&mut inside).collect();
                // More than the value is a format of its own (`{x!r}`, `{x:>9}`), or two statements.
                let [value] = values.as_slice() else {
                    return None;
                };
                pieces(*value, source, language, command)?;
                at = part.end_byte();
            }
            fixed_text(source, at, close.start_byte(), command)
        }
        "function_call_expression" | "call" => {
            if !quotes_its_value(node, source, language) {
                return None;
            }
            command.push(VALUE);
            Some(())
        }
        _ => None,
    }
}

/// Text written in the source. An escape could be a quote or a line's end, so text with a backslash is not taken.
fn fixed_text(source: &[u8], from: usize, to: usize, command: &mut String) -> Option<()> {
    let text = std::str::from_utf8(source.get(from..to)?).ok()?;
    if text.contains(['\\', VALUE]) {
        return None;
    }
    command.push_str(text);
    Some(())
}

/// Whether a call is the language's own way to quote a value for a shell, and not the app's function of that name.
fn quotes_its_value(call: Node, source: &[u8], language: &str) -> bool {
    let Ok(file) = std::str::from_utf8(source) else {
        return false;
    };
    let text = |n: Option<Node>| n.and_then(|n| n.utf8_text(source).ok()).unwrap_or("");
    let has = |pattern: &str| regex::Regex::new(pattern).is_ok_and(|re| re.is_match(file));
    match language {
        "php" => {
            let name = text(call.child_by_field_name("function")).to_ascii_lowercase();
            name.trim_start_matches('\\') == "escapeshellarg"
                && !has(r"(?i)\bfunction\s+&?\s*escapeshellarg\b")
        }
        "python" => {
            let name = text(call.child_by_field_name("function"));
            (name == "shlex.quote"
                && has(r"(?m)^[ \t]*import[ \t]+(?:[\w.]+[ \t]*,[ \t]*)*shlex[ \t]*(?:$|[,;#\r])"))
                || (name == "quote"
                    && has(r"(?m)^from[ \t]+shlex[ \t]+import[ \t]+quote[ \t]*(?:$|[;#\r])")
                    && !has(r"\bdef[ \t]+quote\b|\bimport\b[^\n]*\bas[ \t]+quote\b|\bquote[ \t]*="))
        }
        "ruby" => {
            let (receiver, method) = (
                text(call.child_by_field_name("receiver")),
                text(call.child_by_field_name("method")),
            );
            ((matches!(receiver, "Shellwords" | "::Shellwords")
                && matches!(method, "escape" | "shellescape"))
                || (method == "shellescape" && !receiver.is_empty()))
                && !has(r"\bdef[ \t]+(?:self\.)?(?:shell)?escape\b|\bmodule[ \t]+Shellwords\b")
        }
        _ => false,
    }
}

/// Whether each `VALUE` in a command is read by one shell, outside any quotes, as an argument and not as the program.
fn quoting_holds(command: &str) -> bool {
    // What a shell reads as another command, a variable, a comment, or a text that ends elsewhere is not followed.
    if command.contains(['`', '$', '#']) || command.contains("<<") || command.contains("<(") {
        return false;
    }
    let mut quote = None;
    let mut commands: Vec<Vec<String>> = vec![Vec::new()];
    let mut word: Option<String> = None;
    for c in command.chars() {
        match (quote, c) {
            (Some(_), VALUE) => return false,
            (Some(open), _) if c == open => quote = None,
            (None, '\'' | '"') => {
                quote = Some(c);
                word.get_or_insert_default();
            }
            (None, _) if c.is_whitespace() || ";|&()<>".contains(c) => {
                commands
                    .last_mut()
                    .expect("one at least")
                    .extend(word.take());
                if matches!(c, '\n' | '\r' | ';' | '|' | '&' | '(' | ')') {
                    commands.push(Vec::new());
                }
            }
            _ => word.get_or_insert_default().push(c),
        }
    }
    commands.last_mut().expect("one at least").extend(word);
    if quote.is_some() {
        return false;
    }
    let named = |word: &str, among: &[&str]| {
        let name = word
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(word)
            .to_ascii_lowercase();
        among.contains(&name.strip_suffix(".exe").unwrap_or(&name))
    };
    commands.iter().all(|words| {
        // `(a)` and `a;` leave an empty command behind.
        let Some(program) = words.first() else {
            return true;
        };
        // `NAME=value program` sets a variable, and some variables name a program to run.
        program != "."
            && !program.contains([VALUE, '='])
            && !words.iter().any(|w| named(w, RUNS_ITS_ARGUMENTS))
            && words.windows(2).all(|pair| {
                !pair[1].contains(VALUE)
                    || !(named(&pair[0], TAKES_A_SCRIPT)
                        || takes_code(&pair[0])
                        // `php -r` is given code, and `rm -r` a folder.
                        || (pair[0] == "-r" && named(program, TAKES_A_SCRIPT)))
            })
            && words.iter().all(|w| {
                w.split_once(VALUE)
                    .is_none_or(|(before, _)| !takes_code(before.trim_end_matches('=')))
            })
    })
}

/// An option that is often given code or a command to run: `-c`, `-e`, `-x`, `--exec`, `--to-command`.
fn takes_code(option: &str) -> bool {
    if let Some(long) = option.strip_prefix("--") {
        return [
            "command", "cmd", "exec", "eval", "shell", "run", "rsh", "prog", "script", "pack",
        ]
        .iter()
        .any(|name| long.contains(name));
    }
    option.starts_with('-') && option.ends_with(['c', 'e', 'x', 'I'])
}
