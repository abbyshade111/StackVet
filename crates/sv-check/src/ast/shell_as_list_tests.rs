//! A shell given its command in a list, and the ordinary calls the shell-command and dynamic-code rules used to report
//! for their name alone (backlog 1077, ADR-135).

use super::*;
use std::path::PathBuf;

const SHELL: &str = "ast.shell-command";
const LIST: &str = "ast.shell-command-as-list";
const CODE: &str = "ast.dynamic-code-execution";

/// A line of code, and which of the three rules report it.
#[rustfmt::skip]
const CASES: &[(&str, &str, &[&str])] = &[
    ("python", r#"subprocess.run(["sh", "-c", cmd])"#, &[LIST]),
    ("python", r#"subprocess.run(["bash", "-c", f"ls {d}"])"#, &[LIST]),
    ("python", r#"subprocess.Popen(["/bin/sh", "-c", "ls " + d], stdout=PIPE)"#, &[LIST]),
    ("python", r#"subprocess.run(["git", "log", branch])"#, &[]),
    ("python", r#"subprocess.run(["sh", "-c", "ls -la"])"#, &[]),
    ("python", r#"subprocess.run(["docker", "exec", box, "sh", "-c", cmd])"#, &[LIST]),
    ("python", r#"os.execl("/bin/sh", "sh", "-c", cmd)"#, &[LIST]),
    ("python", r#"subprocess.run([os.environ["SHELL"], "-lc", cmd])"#, &[LIST]),
    ("python", r#"subprocess.run((shell, "-c", "ls " + d))"#, &[LIST]),
    ("python", r#"subprocess.run(["ping", "-c", str(n), host])"#, &[]),
    ("python", r#"subprocess.run(["psql", "-c", sql])"#, &[]),
    ("python", r#"subprocess.run([sys.executable, "-c", code])"#, &[]),
    ("python", r#"subprocess.run(["sh", "-c", 'ls "$1"', "sh", d])"#, &[]),
    ("python", r#"subprocess.run(["sh", "build.sh", target])"#, &[]),
    ("javascript", "spawn('sh', ['-c', cmd])", &[LIST]),
    ("javascript", "child_process.execFile('/bin/sh', ['-c', `ls ${d}`], cb)", &[LIST]),
    ("javascript", "spawn('cmd.exe', ['/c', cmd])", &[LIST]),
    ("javascript", "spawn('git', ['log', branch])", &[]),
    ("javascript", "spawn('sh', ['-c', 'ls -la'])", &[]),
    ("javascript", "spawn(process.env.SHELL || 'sh', ['-c', cmd])", &[LIST]),
    ("javascript", "spawn(isWindows ? 'cmd' : 'sh', ['-c', cmd])", &[LIST]),
    ("javascript", "spawn('ping', ['-c', count, host])", &[]),
    ("javascript", r#"spawn('sh', ['-c', 'ls "$1"', 'sh', dir])"#, &[]),
    ("javascript", "program.option('-c', '--config', value)", &[]),
    ("javascript", "run('gcc', ['-c', file])", &[]),
    ("typescript", r#"spawnSync("bash", ["-c", cmd])"#, &[LIST]),
    ("ruby", r#"system("sh", "-c", cmd)"#, &[LIST]),
    ("ruby", r#"Open3.capture2e("bash", "-c", cmd)"#, &[LIST]),
    ("ruby", r#"system("ls #{d}")"#, &[SHELL]),
    ("ruby", "Kernel.system(cmd)", &[SHELL]),
    ("ruby", "Process.spawn(cmd)", &[SHELL]),
    ("ruby", "self.system(cmd)", &[SHELL]),
    ("ruby", "conn.exec(sql)", &[]),
    ("ruby", r#"@db.exec("select #{x}")"#, &[]),
    ("ruby", r#"system("sh", "-c", "ls")"#, &[]),
    ("php", "<?php proc_open(['sh', '-c', $cmd], $s, $p);", &[SHELL, LIST]),
    ("php", r#"<?php proc_open(["bash", "-c", "ls $d"], $s, $p);"#, &[SHELL, LIST]),
    ("php", "<?php $ssh->exec($cmd);", &[SHELL]),
    ("php", r#"<?php exec("ls $d");"#, &[SHELL]),
    ("php", "<?php proc_open($cmd, $s, $p);", &[SHELL]),
    ("php", "<?php $pdo->exec($sql);", &[]),
    ("php", "<?php $this->db->exec($sql);", &[]),
    ("php", "<?php proc_open(['git', 'log', $branch], $spec, $pipes);", &[]),
    ("php", "<?php assert($count > 0);", &[]),
    ("php", "<?php assert($user instanceof User);", &[]),
    ("php", "<?php assert($ok);", &[]),
    ("php", "<?php assert($a === 'x');", &[]),
    ("php", r#"<?php assert("is_int($x)");"#, &[CODE]),
    ("php", "<?php assert($_GET['check']);", &[CODE]),
    ("php", "<?php assert('is_int(' . $x . ')');", &[CODE]),
    ("php", "<?php assert($_GET['a'] === 'b');", &[]),
    ("php", r#"<?php proc_open(["bash", "-o", "pipefail", "-c", $cmd], $s, $p);"#, &[SHELL, LIST]),
    ("java", r#"class A { void f(String b) { new ProcessBuilder("sh", "-c", b).start(); } }"#, &[LIST]),
    ("java", r#"class A { void f(String b) { pb.command("sh", "-c", b); } }"#, &[LIST]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"sh", "-c", b}); } }"#, &[SHELL, LIST]),
    ("java", r#"class A { void f(String b) { new ProcessBuilder(List.of("cmd.exe", "/c", b)); } }"#, &[LIST]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"bash", "-lc", b}); } }"#, &[SHELL, LIST]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"cmd", "/C", b}); } }"#, &[SHELL, LIST]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"git", "log", "--all", b}); } }"#, &[]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"/usr/bin/git", "log", b}); } }"#, &[]),
    ("java", "class A { void f(String b) { bus.command(b); } }", &[]),
    ("java", r#"class A { void f(String b) { new ProcessBuilder("ping", "-c", b); } }"#, &[]),
    ("java", r#"class A { void f(String b) { Runtime.getRuntime().exec(new String[]{"env", "sh", "-c", b}); } }"#, &[SHELL, LIST]),
    ("kotlin", r#"fun f(b: String) { ProcessBuilder("sh", "-c", b).start() }"#, &[LIST]),
    ("kotlin", r#"fun f(b: String) { ProcessBuilder(listOf("sh", "-c", b)).start() }"#, &[LIST]),
    ("kotlin", r#"fun f(b: String) { Runtime.getRuntime().exec(arrayOf("sh", "-c", b)) }"#, &[SHELL, LIST]),
    ("kotlin", "fun f(b: String) { Runtime.getRuntime().exec(b) }", &[SHELL]),
    ("kotlin", r#"fun f(b: String) { Runtime.getRuntime().exec(arrayOf("git", "log", b)) }"#, &[]),
    ("kotlin", "fun f() { server.start(wait = true) }", &[]),
    ("kotlin", "fun f() { embeddedServer(Netty, port = 8080).start(true) }", &[]),
    ("csharp", r#"class A { void F(string d) { Process.Start("/bin/bash", $"-c \"{d}\""); } }"#, &[LIST]),
    ("csharp", r#"class A { void F(string d) { var i = new ProcessStartInfo("cmd.exe", "/c " + d); } }"#, &[LIST]),
    ("csharp", r#"class A { void F(string d) { Process.Start(new ProcessStartInfo { FileName = "cmd.exe", Arguments = $"/c {d}" }); } }"#, &[LIST]),
    ("csharp", r#"class A { void F(string d) { p.StartInfo.Arguments = "/c " + d; } }"#, &[LIST]),
    ("csharp", r#"class A { void F(string d) { Process.Start("cmd.exe", "/c dir " + d); } }"#, &[LIST]),
    ("csharp", "class A { void F(string c) { Process.Start(c); } }", &[SHELL]),
    ("csharp", "class A { void F(string c) { System.Diagnostics.Process.Start(c); } }", &[SHELL]),
    ("csharp", "class A { void F(string c) { Process.Start(new ProcessStartInfo(c)); } }", &[SHELL]),
    ("csharp", r#"class A { void F(string c) { Process.Start("sh", new[] { "-c", c }); } }"#, &[LIST]),
    ("csharp", r#"class A { void F() { Process.Start("cmd.exe", "/c dir"); } }"#, &[]),
    ("csharp", "class A { void F(int s) { timer.Start(s); } }", &[]),
    ("csharp", "class A { void F(object s) { thread.Start(s); } }", &[]),
    ("csharp", r#"class A { void F() { Process.Start(new ProcessStartInfo("git")); } }"#, &[]),
    ("csharp", r#"class A { void F(string u) { Process.Start("git", new[] { "log", u }); } }"#, &[]),
    ("csharp", r#"class A { void F(string h) { p.StartInfo.Arguments = $"-c 4 {h}"; } }"#, &[]),
    ("csharp", r#"class A { void F(string h) { p.StartInfo.Arguments = "build " + h; } }"#, &[]),
    ("c", r#"void f(char *b) { execl("/bin/sh", "sh", "-c", b, NULL); }"#, &[LIST]),
    ("c", r#"void f(char *b) { execlp("sh", "sh", "-c", b, (char *)NULL); }"#, &[LIST]),
    ("c", r#"void f(char *b) { char *a[] = {"sh", "-c", b, NULL}; execv("/bin/sh", a); }"#, &[LIST]),
    ("c", r#"void f(char *b) { execlp("ping", "ping", "-c", b, NULL); }"#, &[]),
    ("cpp", r#"void f(const char *b) { execl("/bin/sh", "sh", "-c", b, NULL); }"#, &[LIST]),
    // An option between the shell and its `-c`.
    ("python", r#"subprocess.run(["bash", "-o", "pipefail", "-c", cmd])"#, &[LIST]),
    ("python", r#"subprocess.run(["bash", "--norc", "-e", "-c", cmd])"#, &[LIST]),
    ("python", r#"subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", cmd])"#, &[LIST]),
    ("python", r#"subprocess.run(["bash", "run.sh", "-c", conf])"#, &[]),
    ("python", r#"subprocess.run(["bash", script, "-c", conf])"#, &[]),
    ("python", r#"subprocess.run(["docker", "run", "bash", "ping", "-c", n])"#, &[]),
    ("javascript", "spawn('cmd.exe', ['/d', '/s', '/c', cmd])", &[LIST]),
    ("javascript", "spawn('bash', ['-o', 'pipefail', '-c', cmd])", &[LIST]),
    ("javascript", "const a = ['bash', '-e', '-c', cmd]", &[LIST]),
    ("javascript", "spawn('bash', ['build.sh', '-c', conf])", &[]),
    ("typescript", "spawn('cmd.exe', ['/d', '/s', '/c', cmd])", &[LIST]),
    ("ruby", r#"system("bash", "-e", "-c", cmd)"#, &[LIST]),
    ("php", r#"<?php proc_open(["bash", "-e", "-c", $cmd], $s, $p);"#, &[SHELL, LIST]),
    ("java", r#"class A { void f(String b) { new ProcessBuilder("bash", "-o", "pipefail", "-c", b); } }"#, &[LIST]),
    ("kotlin", r#"fun f(b: String) { ProcessBuilder("bash", "-e", "-c", b).start() }"#, &[LIST]),
    ("c", r#"void f(char *b) { execl("/bin/bash", "bash", "-e", "-c", b, NULL); }"#, &[LIST]),
    ("cpp", r#"void f(const char *b) { execl("/bin/bash", "bash", "-e", "-c", b, NULL); }"#, &[LIST]),
    // PHP's full names, and a command run on another computer.
    ("php", "<?php \\exec($cmd);", &[SHELL]),
    ("php", "<?php ssh2_exec($conn, $cmd);", &[SHELL]),
    ("php", "<?php ssh2_exec($conn, 'uptime');", &[]),
    // C#: what the program is, and not the settings it is started with.
    ("csharp", "class A { void F(ProcessStartInfo psi) { Process.Start(psi); } }", &[]),
    ("csharp", "class A { void F() { var pinfo = new ProcessStartInfo(\"uname\"); Process.Start(pinfo); } }", &[]),
    ("csharp", r#"class A { void F(string c) { var psi = new ProcessStartInfo(); psi.FileName = c; Process.Start(psi); } }"#, &[SHELL]),
    ("csharp", r#"class A { void F(string c) { var psi = new ProcessStartInfo(); psi.FileName = "git"; psi.Arguments = c; Process.Start(psi); } }"#, &[]),
    ("csharp", "class A { void F(string c) { p.StartInfo.FileName = c; } }", &[SHELL]),
    ("csharp", "class A { void F(string c) { var i = new ProcessStartInfo { FileName = c }; } }", &[SHELL]),
    ("csharp", "class A { void F(string c) { ProcessStartInfo i = new() { FileName = c }; } }", &[SHELL]),
    ("csharp", "class A { void F(string c) { ProcessStartInfo i = new(c); } }", &[SHELL]),
    ("csharp", r#"class A { void F(string c) { ProcessStartInfo i = new("git", c); } }"#, &[]),
    ("csharp", r#"class A { void F(string c) { Process.Start(new ProcessStartInfo { FileName = "git", Arguments = c }); } }"#, &[]),
    ("csharp", "class A { void F(string c) { dialog.FileName = c; } }", &[]),
    ("csharp", "class A { void F(string c) { var d = new SaveFileDialog { FileName = c }; } }", &[]),
    ("csharp", "class A { void F(string c) { Process.Start(Make(c)); } }", &[SHELL]),
];

fn rules() -> AstRules {
    AstRules::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/ast-rules.json"))
        .expect("rules load")
}

#[test]
fn a_shell_is_found_however_it_is_given_its_command_and_an_ordinary_call_is_not() {
    let rules = rules();
    let mut wrong = Vec::new();
    for (language, code, expected) in CASES {
        let read = read_file(&rules, language, "src/app", code);
        assert!(!read.parse_error, "{language} did not parse: {code}");
        assert!(read.broken.is_empty(), "{:?}", read.broken);
        let found: Vec<&str> = [SHELL, LIST, CODE]
            .into_iter()
            .filter(|rule| read.findings.iter().any(|f| f.rule_id == *rule))
            .collect();
        if found != *expected {
            wrong.push(format!("{language}: `{code}`: {found:?}, not {expected:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// PHP's own `exec` starts a program, and only a connection's `exec` sends a query (backlog 1078).
#[test]
fn a_php_program_started_is_no_query() {
    let rules = rules();
    let sql = |code: &str| {
        let read = read_file(&rules, "php", "src/app.php", code);
        assert!(!read.parse_error, "did not parse: {code}");
        read.findings
            .iter()
            .any(|f| f.rule_id == "ast.sql-built-by-hand")
    };
    for code in ["exec(\"ls $d\")", "exec($cmd)"] {
        assert!(!sql(&format!("<?php {code};")), "{code}");
    }
    for code in [
        "$pdo->exec(\"delete from t where id = $d\")",
        "$this->db->exec($sql)",
        "DB::connection()->exec($sql)",
        "DB::exec($sql)",
        "mysqli_query($db, \"select $d\")",
        "pg_query($db, $sql)",
        "query($sql)",
        "$exec->query($sql)",
        "execute()->query($sql)",
        "Ex::select(\"select $d\")",
        "DB::select(\"select $d\")",
    ] {
        assert!(sql(&format!("<?php {code};")), "{code}");
    }
}

/// The list rule only ever reports: finding none is no evidence that no shell is given a command.
#[test]
fn the_list_rule_credits_nothing() {
    let rules = rules();
    let rule = rules.rules().find(|r| r.id == LIST).expect("it is shipped");
    assert_eq!(rule.requirement_ids, ["V1.2.5"]);
    assert!(rule.findings_only);
}
