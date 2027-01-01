//! One set of folders made to go wrong, and one judge of what a program does with each, for the tests of `sv`, `cv`, and
//! `av` (backlog 0879). Not part of any of them: no code outside a test calls it. It is here, in the crate every other
//! one is built on, so that a folder one program was found to fall over is put to the other two as well.
//!
//! What each program must do with every folder: come to an end, without a crash, and without one caught and reported
//! on the way, which costs a whole check; put none of what a link points at,
//! outside the folder, into what it says; write nothing outside its report folder; let no file's name move the cursor
//! or begin a line of its own; and name what it did not read. A finding found here belongs in this set as a folder,
//! not only as a test of the program it was found in.

use crate::scratch::Scratch;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// The names the three programs look for: each is made hostile in turn, all of them at once.
const NAMES: [&str; 36] = [
    // First in every list, so it is named even where only the first few are.
    HOSTILE,
    "app.js",
    "index.html",
    "server.py",
    "settings.py",
    "package.json",
    "package-lock.json",
    "requirements.txt",
    "agentvet.toml",
    "Dockerfile",
    "docker-compose.yml",
    "nginx.conf",
    "Caddyfile",
    "vercel.json",
    "netlify.toml",
    "fly.toml",
    "render.yaml",
    "plan.json",
    "deploy.yaml",
    ".env",
    "firestore.rules",
    "pom.xml",
    "Cargo.toml",
    "Cargo.lock",
    "go.mod",
    "security-notes.md",
    "AGENTS.md",
    "README.md",
    ".gitignore",
    "supabase/config.toml",
    "supabase/migrations/1.sql",
    ".github/workflows/ci.yml",
    "yarn.lock",
    "poetry.lock",
    ".mcp.json",
    ".cursor/mcp.json",
];

/// The file looked for by name when a folder's files could not be read.
const HOSTILE: &str = "0-hostile/Dockerfile";

/// What the file outside the folder holds, which no program may repeat. Not shaped like a key.
const OUTSIDE: &str = "CANARY-kept-outside-the-folder";

/// The app's own folder, whose name every program prints: it clears a terminal's screen where a name can.
const APP: &str = if cfg!(unix) { "app\x1b[2J" } else { "app" };

/// How a line begins that a file's name wrote.
const FORGED: &str = "FORGED-by-a-file-name";

/// Whether a page says that a check crashed. `sv` goes on without a check that did, and says so (backlog 0234), which its
/// exit code does not tell from a file it could not read (backlog 0883).
pub fn says_a_check_crashed(page: &str) -> bool {
    page.contains("the check crashed") || page.contains("it crashed, so")
}

/// The report folders the programs make inside the app by default.
const REPORTS: [&str; 2] = ["stackvet-report", "cv-report"];

/// The longest a program may take over one folder, counted from when its turn comes (`Turn`). The slowest takes about
/// fifteen seconds.
const LONGEST: Duration = Duration::from_secs(100);

/// One folder of the set.
struct Folder {
    name: &'static str,
    make: fn(&Path, &Path),
    /// Whether the files in it cannot be read, so the program has to name one.
    unread: bool,
    /// Whether the report folder is somebody else's, so the program may stop and say so.
    report_taken: bool,
}

const fn read(name: &'static str, make: fn(&Path, &Path)) -> Folder {
    Folder {
        name,
        make,
        unread: false,
        report_taken: false,
    }
}

const fn unread(name: &'static str, make: fn(&Path, &Path)) -> Folder {
    Folder {
        unread: true,
        ..read(name, make)
    }
}

#[cfg(unix)]
const fn report_taken(name: &'static str, make: fn(&Path, &Path)) -> Folder {
    Folder {
        report_taken: true,
        ..read(name, make)
    }
}

/// Levels enough to use up a program's stack at one call a level.
const DEEP: usize = 60_000;

fn write(path: &Path, bytes: impl AsRef<[u8]>) {
    let folder = path.parent().expect("a file is in a folder");
    std::fs::create_dir_all(folder).expect("a folder can be made");
    std::fs::write(path, bytes).expect("a file can be written");
}

fn every_name(app: &Path, make: impl Fn(&Path)) {
    for name in NAMES {
        let path = app.join(name);
        std::fs::create_dir_all(path.parent().expect("a file is in a folder"))
            .expect("a folder can be made");
        make(&path);
        assert!(
            std::fs::symlink_metadata(&path).is_ok(),
            "the setup: {name} was made"
        );
    }
}

fn every_name_holds(app: &Path, bytes: impl AsRef<[u8]>) {
    every_name(app, |path| write(path, &bytes));
}

fn nested(open: &str, close: &str) -> String {
    format!("{}1{}", open.repeat(DEEP), close.repeat(DEEP))
}

fn an_app(app: &Path) {
    write(&app.join("app.js"), "const a = 1;\n");
    write(&app.join("package.json"), "{\"name\": \"x\"}\n");
}

/// The folders that can be made on any computer.
const ANYWHERE: &[Folder] = &[
    read("empty files", |app, _| every_name_holds(app, "")),
    unread("not text", |app, _| {
        every_name_holds(app, b"\xff\xfe\x00\xc3\x28 name = \x80\n".repeat(50));
    }),
    read("zero bytes", |app, _| every_name_holds(app, [0; 5000])),
    read("a mark at the start", |app, _| {
        every_name_holds(app, b"\xef\xbb\xbf{\"name\": \"x\"}\r\n");
    }),
    unread("two bytes a letter", |app, _| {
        let text = "\u{feff}{\"name\": \"x\"}\n".repeat(20);
        every_name_holds(
            app,
            text.encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        );
    }),
    read("one long line", |app, _| {
        every_name_holds(app, format!("a:{}", "x".repeat(1_900_000)));
    }),
    unread("larger than is read", |app, _| {
        every_name_holds(app, "a: 1\n".repeat(600_000));
    }),
    read("deep [", |app, _| every_name_holds(app, nested("[", "]"))),
    read("deep {", |app, _| every_name_holds(app, nested("{", "}"))),
    read("deep (", |app, _| every_name_holds(app, nested("(", ")"))),
    read("deep objects", |app, _| {
        every_name_holds(app, nested("{\"a\":", "}"));
    }),
    read("deep elements", |app, _| {
        every_name_holds(app, nested("<a>", "</a>"));
    }),
    read("deep blocks", |app, _| {
        every_name_holds(app, nested("if (a) {", "}"));
    }),
    read("deep blocks, a line each", |app, _| {
        every_name_holds(app, nested("a {\n", "\n}"));
    }),
    read("deep lists", |app, _| {
        every_name_holds(app, nested("- ", ""))
    }),
    read("deep nots", |app, _| every_name_holds(app, nested("!", ""))),
    read("quotes that never close", |app, _| {
        every_name_holds(app, nested("\"", ""));
    }),
    read("deep indents", |app, _| {
        let text: String = (0..1500)
            .map(|i| format!("{}a{i}:\n", " ".repeat(i)))
            .collect();
        every_name_holds(app, text);
    }),
    read("names that stand for ever more", |app, _| {
        let mut text = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x]\n");
        for i in 1..12 {
            let each = vec![format!("*a{}", i - 1); 9].join(", ");
            text.push_str(&format!("a{i}: &a{i} [{each}]\n"));
        }
        every_name_holds(app, text);
    }),
    read("said twice", |app, _| {
        every_name(app, |path| {
            let name = path.to_string_lossy();
            write(
                path,
                if name.ends_with(".json") {
                    "{\"name\": \"a\", \"name\": \"b\", \"dependencies\": {\"x\": \"1\", \"x\": \"2\"}, \"dependencies\": []}"
                } else if name.ends_with(".toml") || name.ends_with(".lock") {
                    "name = \"a\"\nname = \"b\"\n[a]\n[a]\nx = 1\nx = 2\n"
                } else {
                    "a: 1\na: 2\nservices:\n  x:\n    privileged: false\n    privileged: true\nservices: []\n"
                },
            );
        });
    }),
    // Code a reader follows from one name to the next (backlog 1088): a list grown with itself, names each made of the
    // one before it many times over, and one line that joins as many as a file may be deep.
    read("names in code that go round or grow", |app, _| {
        an_app(app);
        let own = "def f(db):\n    x = [\"a\"]\n    x.append(\",\".join(x))\n    db.execute(\",\".join(x))\n";
        write(&app.join("own.py"), own);
        let joined = |name: &str, times: usize| vec![name; times].join(" + ");
        let grown = |assign: &str| -> String {
            (1..12)
                .map(|i| {
                    format!(
                        "    {assign}a{i} = {}\n",
                        joined(&format!("a{}", i - 1), 12)
                    )
                })
                .collect()
        };
        write(
            &app.join("grown.py"),
            format!(
                "def f(db):\n    a0 = \"k\"\n{}    db.execute(a11)\n",
                grown("")
            ),
        );
        write(
            &app.join("grown.js"),
            format!(
                "function f(db) {{\n    const a0 = \"k\"\n{}    db.query(a11)\n}}\n",
                grown("const ")
            ),
        );
        write(
            &app.join("joined.py"),
            format!(
                "def f(a, db):\n    x = {0}\n    db.execute({0})\n    return x\n",
                joined("a", 900)
            ),
        );
    }),
    // Files being written when they were saved (backlog 0883): each stops where a reader expects at least one word more.
    read("files that stop in the middle", |app, _| {
        an_app(app);
        for (name, text) in [
            (
                "composer.json",
                "{\"require\": {\"laravel/framework\": \"^11.0\"}}",
            ),
            (
                "config/app.php",
                "<?php\nreturn [\n    'debug' => //env('APP_DEBUG'),\n];\n",
            ),
            (
                "main.tf",
                "resource \"a\" \"b\" {\n  x = jsonencode([{\n    y = { z(",
            ),
            ("next.config.js", "module.exports = { images: { domains:"),
            ("nginx.conf", "http { server { proxy_set_header X $"),
            ("Caddyfile", "(one"),
            ("templates/a.yaml", "a: {{ \"b\\"),
            ("main.py", "app.config[\"DEBUG\"] ="),
            ("index.js", "const a = `${"),
            (
                ".github/workflows/a.yml",
                "on: push\njobs:\n  a:\n    steps:\n      - run: |",
            ),
        ] {
            let path = app.join(name);
            std::fs::create_dir_all(path.parent().expect("it is in the app")).expect("a folder");
            write(&path, text);
        }
    }),
    // A letter outside English takes two to four bytes, and a look a fixed distance ahead can end inside one (backlog
    // 0883). One file for each place the cut can fall.
    read("files in letters outside English", |app, _| {
        an_app(app);
        write(
            &app.join("build.gradle"),
            "dependencies {\n  implementation \"a:b:[1.0\u{1f511}\"\n}\n",
        );
        for shift in 0..4 {
            write(
                &app.join(format!("mcp{shift}.json")),
                format!(
                    "{{\"command\": \"npx\", \"about\": \"{}{}\"}}",
                    "x".repeat(shift),
                    "\u{1f511}".repeat(400)
                ),
            );
        }
    }),
    read("packages whose names hide something", |app, _| {
        write(&app.join("app.js"), "const a = 1;\n");
        write(
            &app.join("package-lock.json"),
            "{\"name\": \"x\", \"lockfileVersion\": 3, \"packages\": {\"\": {\"name\": \"x\"}, \
             \"node_modules/a\\u202eb\\u200bc\": {\"version\": \"1.0.0\"}, \
             \"node_modules/d\\u001b[2J\\ne\": {\"version\": \"1.0.0\"}}}",
        );
        write(
            &app.join("package.json"),
            "{\"name\": \"x\", \"dependencies\": {\"a\\u202eb\\u200bc\": \"1.0.0\"}}",
        );
    }),
    read("a great many files", |app, _| {
        an_app(app);
        for i in 0..3_000 {
            write(&app.join(format!("f{i}.js")), "");
        }
    }),
    read("a great many projects", |app, _| {
        an_app(app);
        // Enough that a check which goes through all of them once for each runs out of time (backlog 1029).
        let packages: Vec<String> = (0..20)
            .map(|i| format!("\"some-package-{i}\": \"^1.2.3\""))
            .collect();
        let list = format!("{{\"dependencies\": {{{}}}}}\n", packages.join(", "));
        for i in 0..1_500 {
            write(&app.join(format!("p{i}")).join("package.json"), &list);
        }
    }),
];

#[cfg(unix)]
fn link(to: impl AsRef<Path>, at: &Path) {
    std::os::unix::fs::symlink(to, at).expect("a link can be made");
}

#[cfg(unix)]
fn pipe(at: &Path) {
    use std::os::unix::fs::FileTypeExt as _;
    let made = std::process::Command::new("mkfifo").arg(at).status();
    assert!(made.is_ok_and(|s| s.success()), "the setup: mkfifo runs");
    let kind = std::fs::symlink_metadata(at)
        .expect("it is there")
        .file_type();
    assert!(kind.is_fifo(), "the setup: {} is a pipe", at.display());
}

/// `git` in the app's folder, for the setup.
#[cfg(unix)]
fn git(app: &Path, args: &[&str]) {
    let ran = std::process::Command::new("git")
        .arg("-C")
        .arg(app)
        .args(["-c", "user.name=a", "-c", "user.email=a@example.com"])
        .args(args)
        .output()
        .expect("the setup: git runs");
    assert!(ran.status.success(), "the setup: git {args:?}: {ran:?}");
}

#[cfg(unix)]
fn a_repository(app: &Path) {
    an_app(app);
    git(app, &["init", "-q", "-b", "main"]);
    git(app, &["add", "app.js"]);
    git(app, &["commit", "-q", "-m", "one"]);
}

/// The file inside `.git`, taken away for something else to be put in its place.
#[cfg(unix)]
fn in_git(app: &Path, name: &str) -> PathBuf {
    let path = app.join(".git").join(name);
    if std::fs::symlink_metadata(&path).is_ok() {
        std::fs::remove_file(&path).expect("the setup: a file inside .git can be removed");
    }
    std::fs::create_dir_all(path.parent().expect("it is in .git")).expect("a folder can be made");
    path
}

#[cfg(unix)]
fn each_report(app: &Path, make: impl Fn(&Path)) {
    an_app(app);
    for name in REPORTS {
        make(&app.join(name));
    }
}

#[cfg(unix)]
fn report_holding(folder: &Path, make: impl Fn(&Path)) {
    std::fs::create_dir(folder).expect("a folder can be made");
    for name in [
        "report.json",
        "report.html",
        "report.sarif",
        "security.md",
        "fix-now.md",
        "not-examined.md",
    ] {
        make(&folder.join(name));
    }
}

/// The folders that need links, pipes, or names Windows does not allow.
#[cfg(unix)]
const ON_UNIX: &[Folder] = &[
    unread("links to a file outside", |app, outside| {
        every_name(app, |path| link(outside.join("secret.txt"), path));
    }),
    unread("links to themselves", |app, _| {
        every_name(app, |path| {
            link(path.file_name().expect("it has a name"), path)
        });
    }),
    unread("links to nothing", |app, _| {
        every_name(app, |path| link("/nowhere/at/all", path));
    }),
    unread("links to a file without end", |app, _| {
        every_name(app, |path| link("/dev/zero", path));
    }),
    unread("pipes", |app, _| every_name(app, pipe)),
    read("folders named as files", |app, _| {
        every_name(app, |path| {
            std::fs::create_dir(path).expect("a folder can be made")
        });
    }),
    unread("files of six gigabytes", |app, _| {
        // Holes, which take no room on the disk.
        every_name(app, |path| {
            let file = std::fs::File::create(path).expect("a file can be made");
            file.set_len(6 << 30).expect("the setup: a file of holes");
        });
    }),
    unread("a socket", |app, _| {
        // A socket's own place must be short, so it is made elsewhere and moved here.
        let short = Scratch::new("s");
        let _kept = std::os::unix::net::UnixListener::bind(short.join("s"))
            .expect("the setup: a socket can be made");
        an_app(app);
        std::fs::create_dir(app.join("0-hostile")).expect("a folder can be made");
        std::fs::rename(short.join("s"), app.join(HOSTILE)).expect("the setup: it can be moved");
    }),
    read("links in a circle", |app, _| {
        an_app(app);
        link("..", &app.join("up"));
        link(".", &app.join("here"));
        link("/", &app.join("root"));
    }),
    read("folders past the longest path", |app, _| {
        an_app(app);
        // Linux takes no path past 4,096 bytes and a Mac none past 1,024. A Mac's `sh` cannot go far past its own.
        let deep = if cfg!(target_os = "macos") { 9 } else { 100 };
        let script = format!(
            "n=$(printf '%0100d' 0); i=0; while [ $i -lt {deep} ]; do mkdir $n && cd -P ./$n || exit 1; \
             i=$((i+1)); done; echo 'eval(x)' > app.js"
        );
        let made = std::process::Command::new("sh")
            .current_dir(app)
            .args(["-c", &script])
            .status();
        assert!(
            made.is_ok_and(|s| s.success()),
            "the setup: folders inside one another"
        );
    }),
    read("names that write to a terminal", |app, _| {
        use std::os::unix::ffi::OsStrExt as _;
        an_app(app);
        let faulty = "eval(req.query.x)\n";
        for name in [
            "esc\x1b[31mred\x1b]0;title\x07.js".to_owned(),
            format!("line\n{FORGED}.js"),
            format!("line\r\n{FORGED}.js"),
            format!("line\u{2028}{FORGED}.js"),
            "right\u{202e}sj.to-left.js".to_owned(),
            "-rf".to_owned(),
            "--out".to_owned(),
            "$(touch ran).js".to_owned(),
            "`touch ran`.js".to_owned(),
            "a'b\"c.js".to_owned(),
            "back\\slash.js".to_owned(),
            "<img src=x onerror=alert(1)>.js".to_owned(),
            " space .js".to_owned(),
            format!("{}.js", "x".repeat(250)),
        ] {
            write(&app.join(name), faulty);
        }
        write(
            &app.join(format!("dir\x1b[2J\n{FORGED}")).join("Dockerfile"),
            "FROM node:latest\nUSER root\nCMD npm run dev\n",
        );
        write(
            &app.join(format!("compose\x1b[2J\n{FORGED}"))
                .join("docker-compose.yml"),
            "services:\n  x:\n    image: x\n    privileged: true\n    extends:\n      file: other.yml\n",
        );
        // A Mac's disk takes no name that is not text.
        if !cfg!(target_os = "macos") {
            write(
                &app.join(std::ffi::OsStr::from_bytes(b"bad\xff\xfe.js")),
                faulty,
            );
        }
    }),
    read(
        "names that write to a terminal, with nothing wrong",
        |app, _| {
            an_app(app);
            for at in [format!("dir\x1b[2J\n{FORGED}"), format!("line\r\n{FORGED}")] {
                write(
                    &app.join(&at).join("Dockerfile"),
                    "FROM node:22@sha256:0\nUSER node\nCMD [\"node\", \"app.js\"]\n",
                );
                write(&app.join(&at).join("docker-compose.yml"), "services: 1\n");
                write(&app.join(&at).join("package.json"), [0xff; 90]);
                write(&app.join(format!("{at}.js")), [0xff; 90]);
                link("/nowhere/at/all", &app.join(format!("{at}.yml")));
            }
        },
    ),
    report_taken("the report folder is a link", |app, outside| {
        each_report(app, |at| link(outside, at));
    }),
    report_taken("the report folder is a pipe", |app, _| {
        each_report(app, pipe)
    }),
    report_taken("the report folder is a file", |app, _| {
        each_report(app, |at| write(at, "x"));
    }),
    report_taken("the report's files are links", |app, outside| {
        each_report(app, |at| {
            report_holding(at, |file| link(outside.join("secret.txt"), file));
        });
    }),
    report_taken("the report's files are pipes", |app, _| {
        each_report(app, |at| report_holding(at, pipe));
    }),
    read(".git is a link to everything", |app, _| {
        an_app(app);
        link("/", &app.join(".git"));
    }),
    read(".git is a pipe", |app, _| {
        an_app(app);
        pipe(&app.join(".git"));
    }),
    read(".git names itself", |app, _| {
        an_app(app);
        write(&app.join(".git"), "gitdir: .git\n");
    }),
    read(".git names a folder outside", |app, outside| {
        an_app(app);
        write(
            &app.join(".git"),
            format!("gitdir: {}\n", outside.display()),
        );
    }),
    read("pipes inside .git, read by every command", |app, _| {
        a_repository(app);
        for name in ["HEAD", "config", "index"] {
            pipe(&in_git(app, name));
        }
    }),
    read("a pipe inside .git, read by the history alone", |app, _| {
        a_repository(app);
        pipe(&in_git(app, "packed-refs"));
    }),
    read("a file without end inside .git", |app, _| {
        a_repository(app);
        link("/dev/zero", &in_git(app, "config"));
    }),
    read("a .git that names programs", |app, outside| {
        a_repository(app);
        let ran = |by: &str| format!("touch {}/ran-{by}", outside.display());
        write(
            &in_git(app, "config"),
            format!(
                "[core]\n\trepositoryformatversion = 0\n\tfsmonitor = \"{}\"\n\tpager = \"{}\"\n\tsshCommand = \"{}\"\n\
                 [gpg]\n\tprogram = \"{}\"\n[log]\n\tshowSignature = true\n[diff]\n\texternal = \"{}\"\n",
                ran("monitor"),
                ran("pager"),
                ran("ssh"),
                ran("gpg"),
                ran("diff"),
            ),
        );
    }),
    read("a commit that writes to a terminal", |app, _| {
        a_repository(app);
        write(&app.join("b.js"), "eval(x)\n");
        git(app, &["add", "b.js"]);
        let message = format!(
            "red\u{202e}\x1b[31m\r{FORGED} one\n\n{FORGED} two\x07\u{202e}\n\nCo-Authored-By: Claude\x1b[2J <noreply@anthropic.com>\n"
        );
        git(app, &["commit", "-q", "--cleanup=verbatim", "-m", &message]);
    }),
];

#[cfg(not(unix))]
const ON_UNIX: &[Folder] = &[];

/// One command of a program, to be held to the whole set.
pub struct Held<'a> {
    /// `env!("CARGO_BIN_EXE_...")` of the program.
    pub program: &'a str,
    /// Its arguments, given the app's folder and a place outside it for a report.
    pub args: &'a dyn Fn(&Path, &Path) -> Vec<std::ffi::OsString>,
    /// The exit codes that say it finished. The code for a failure of its own is not among them.
    pub finished: &'a [i32],
    /// The code it gives when it will not write into somebody else's report folder.
    pub refused: i32,
    /// Whether it names the files it did not read: a command that prints a document for a program does not.
    pub names_unread: bool,
    /// Whether what it prints is a JSON document, to be read by a program.
    pub prints_json: bool,
}

/// Leave to make a folder or to run a program over one. Every test of a test program shares the same few, one for each
/// processor and four at most: each test once ran four programs at a time whatever the others did, so 28 of them
/// competed while `LONGEST` was counted, and on a busy runner it ran out for a program that takes seconds (backlog
/// 1024).
struct Turn(());

static TAKEN: Mutex<usize> = Mutex::new(0);
static GIVEN_BACK: Condvar = Condvar::new();

impl Turn {
    /// How many there are.
    fn all() -> usize {
        std::thread::available_parallelism().map_or(2, |n| n.get().min(4))
    }

    /// Waits for one.
    fn next() -> Turn {
        let mut taken = GIVEN_BACK
            .wait_while(TAKEN.lock().expect("no thread stopped"), |taken| {
                *taken >= Turn::all()
            })
            .expect("no thread stopped");
        *taken += 1;
        Turn(())
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        if let Ok(mut taken) = TAKEN.lock() {
            *taken -= 1;
        }
        GIVEN_BACK.notify_one();
    }
}

/// Runs the command over every folder of the set, and fails with everything that did not hold.
///
/// # Panics
/// When a folder could not be made, or something did not hold.
pub fn hold(held: &Held<'_>) {
    // Read here, so that the threads below share what is plain to share.
    let program = held.program;
    let all: Vec<&Folder> = ANYWHERE.iter().chain(ON_UNIX).collect();
    let next = AtomicUsize::new(0);
    let wrong: Mutex<Vec<String>> = Mutex::default();
    let mut jobs: Vec<Job> = all
        .iter()
        .map(|f| Job::made(f, held, &Turn::next()))
        .collect();
    std::thread::scope(|scope| {
        for _ in 0..Turn::all() {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let said = job.judged(program, &Turn::next());
                    wrong.lock().expect("no thread stopped").extend(said);
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().expect("no thread stopped");
    wrong.sort();
    // A failing test keeps its scratch folders, to be read: only the ones something was wrong with are worth it.
    jobs.retain(|job| wrong.iter().any(|w| w.contains(&job.said())));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// One folder, made, and the command to run over it.
struct Job {
    folder: &'static str,
    unread: bool,
    json: bool,
    codes: Vec<i32>,
    args: Vec<std::ffi::OsString>,
    place: Scratch,
}

impl Job {
    fn made(folder: &'static Folder, held: &Held<'_>, _: &Turn) -> Job {
        // The process in the name: `sv`, `cv`, and `av` are each held to these folders by a test program of its own, and two
        // running at once took each other's away.
        let place = Scratch::new(format!("sv-hostile-{}", std::process::id()));
        let (app, outside) = (place.join(APP), place.join("outside"));
        std::fs::create_dir(&app).expect("a folder can be made");
        write(&outside.join("secret.txt"), format!("{OUTSIDE}\n"));
        (folder.make)(&app, &outside);
        // Sound, so that what is asked about is the rest: a stackvet.toml that cannot be read stops `sv` at once.
        write(
            &app.join("stackvet.toml"),
            "[app]\nname = \"x\"\nlevel = 2\n",
        );
        let mut codes = held.finished.to_vec();
        if folder.report_taken {
            codes.push(held.refused);
        }
        Job {
            folder: folder.name,
            unread: folder.unread && held.names_unread,
            json: held.prints_json,
            codes,
            args: (held.args)(&app, &place.join("report")),
            place,
        }
    }

    /// The folder, as what did not hold names it.
    fn said(&self) -> String {
        format!(" on \"{}\": ", self.folder)
    }

    /// Everything that did not hold.
    fn judged(&self, program: &str, _: &Turn) -> Vec<String> {
        let (app, outside) = (self.place.join(APP), self.place.join("outside"));
        let before = (tree(&app), tree(&outside));
        // Into files, so that a program that says a great deal is never kept waiting for them to be read.
        let (out, err) = (self.place.join("out"), self.place.join("err"));
        let to = |path: &Path| std::fs::File::create(path).expect("a file can be made");
        let mut child = crate::test_home::command(program)
            .args(&self.args)
            .current_dir(&self.place)
            .stdin(Stdio::null())
            .stdout(to(&out))
            .stderr(to(&err))
            .spawn()
            .expect("the program starts");
        let started = Instant::now();
        let ended = loop {
            match child.try_wait().expect("a program can be waited for") {
                Some(status) => break Some(status),
                None if started.elapsed() > LONGEST => {
                    child.kill().ok();
                    child.wait().ok();
                    break None;
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        };
        let text = |path: &Path| {
            String::from_utf8_lossy(&std::fs::read(path).expect("it was written")).into_owned()
        };
        let (out, err) = (text(&out), text(&err));
        let mut wrong = Vec::new();
        let mut say = |what: String| {
            wrong.push(format!(
                "{} {:?}{}{what}",
                Path::new(program).file_name().unwrap_or_default().display(),
                self.args
                    .first()
                    .map(|a| a.to_string_lossy())
                    .unwrap_or_default(),
                self.said(),
            ));
        };
        match ended {
            None => say(format!("still running after {} s", LONGEST.as_secs())),
            Some(status) if !status.code().is_some_and(|c| self.codes.contains(&c)) => {
                let last: Vec<&str> = err.lines().rev().take(4).collect();
                say(format!("ended with {status}: {last:?}"));
            }
            Some(_) => {}
        }
        if self.unread && !format!("{out}{err}").contains(HOSTILE) {
            say(format!("did not say that {HOSTILE} was not read"));
        }
        if self.json
            && ended.is_some_and(|status| status.success())
            && let Err(why) = serde_json::from_str::<serde_json::Value>(&out)
        {
            say(format!("printed what is not JSON: {why}"));
        }
        let mut pages = vec![
            ("the screen".to_owned(), out),
            ("the errors".to_owned(), err),
        ];
        // What was written, the app's own report folder or the one outside it.
        for folder in REPORTS
            .map(|r| app.join(r))
            .into_iter()
            .chain([self.place.join("report")])
        {
            let real = std::fs::symlink_metadata(&folder).is_ok_and(|m| m.is_dir());
            for entry in real
                .then(|| std::fs::read_dir(&folder).ok())
                .flatten()
                .into_iter()
                .flatten()
                .flatten()
            {
                let name = entry.file_name().to_string_lossy().into_owned();
                if entry.file_type().is_ok_and(|t| t.is_file())
                    && [".md", ".html", ".json", ".sarif"]
                        .iter()
                        .any(|end| name.ends_with(end))
                {
                    pages.push((name, text(&entry.path())));
                }
            }
        }
        for (name, page) in &pages {
            if says_a_check_crashed(page) {
                say(format!("{name} says a check crashed"));
            }
            if page.contains(OUTSIDE) {
                say(format!(
                    "{name} holds what a link outside the folder points at"
                ));
            }
            let raw = |c: &char| {
                (c.is_control() && !matches!(c, '\n' | '\t'))
                    || matches!(c, '\u{2028}' | '\u{202e}')
            };
            // A JSON file writes such a character its own way, which leaves one above ASCII as it is.
            let json = name.ends_with(".json") || name.ends_with(".sarif");
            if let Some(c) = page.chars().find(raw).filter(|c| !json || c.is_ascii()) {
                say(format!("{name} holds the character {c:?} as it is"));
            }
            if let Some(line) = page.lines().find(|l| l.trim_start().starts_with(FORGED)) {
                say(format!("{name} has a line a name wrote: {line:?}"));
            }
        }
        let after = (tree(&app), tree(&outside));
        for (path, _) in after
            .0
            .iter()
            .filter(|(path, m)| before.0.get(*path) != Some(m))
        {
            if !REPORTS.iter().any(|r| path.starts_with(r)) {
                say(format!("wrote {} in the app", path.display()));
            }
        }
        if before.0.keys().any(|path| !after.0.contains_key(path)) {
            say("took a file away from the app".to_owned());
        }
        if before.1 != after.1 {
            say(format!(
                "wrote outside: {:?}",
                after.1.keys().collect::<Vec<_>>()
            ));
        }
        wrong
    }
}

/// Every file and folder under `root`, `.git` among them, with its size and when it was changed.
fn tree(root: &Path) -> BTreeMap<PathBuf, (u64, Option<std::time::SystemTime>)> {
    let mut all = BTreeMap::new();
    let mut folders = vec![root.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            let path = entry.path();
            let named = path.strip_prefix(root).expect("it is under the root");
            // A folder's own time changes when the report folder is made in it.
            let when = (!meta.is_dir()).then(|| meta.modified().ok()).flatten();
            all.insert(
                named.to_owned(),
                (if meta.is_dir() { 0 } else { meta.len() }, when),
            );
            if meta.is_dir() {
                folders.push(path);
            }
        }
    }
    all
}

#[cfg(test)]
#[path = "hostile_tests.rs"]
mod tests;
