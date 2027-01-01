//! Keys in what the next commit would add (backlog 1095; ADR-195), in real repositories: what is found, what is left to
//! another check, what is said not to have been looked at, and each way found to make a commit that adds a key look
//! clean. Every key is built from pieces when the test runs.

use super::*;
use std::path::PathBuf;
use std::process::Command;
use sv_frameworks::scratch::Scratch;

fn no_git() -> bool {
    if Command::new("git").arg("--version").output().is_err() {
        println!("no git here; this needs it");
        crate::test_support::git_may_be_absent();
        return true;
    }
    false
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.email=t@t", "-c", "user.name=t"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?} failed in the test's setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

struct App {
    dir: PathBuf,
    _folder: Scratch,
}

/// A repository with nothing committed.
fn empty(name: &str) -> App {
    let folder = Scratch::new(format!("sv-staged-{name}-{}", std::process::id()));
    let dir = folder.join("app");
    std::fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    App {
        dir,
        _folder: folder,
    }
}

/// A repository with one commit, which holds no key.
fn app(name: &str) -> App {
    let app = empty(name);
    app.add("app.py", "print('hello')\n");
    app.commit();
    app
}

impl App {
    fn write(&self, file: &str, text: impl AsRef<[u8]>) {
        let path = self.dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// Writes `file` and adds it, as `git add` does.
    fn add(&self, file: &str, text: impl AsRef<[u8]>) {
        self.write(file, text);
        git(&self.dir, &["add", "-f", "--", file]);
    }

    fn commit(&self) {
        git(&self.dir, &["commit", "-qm", "a change"]);
    }

    fn look(&self) -> Staged {
        look(&self.dir, rules()).expect("it was looked at")
    }
}

fn rules() -> &'static SecretRules {
    SecretRules::shared().expect("the rules sv ships")
}

/// An AWS access key ID that no example uses, told from others by `n`.
fn key(n: usize) -> String {
    format!("{}{}{:04}", "AKIA", "QZ7RWTN5XKJH", 2000 + n)
}

fn line(n: usize) -> String {
    format!("KEY_ID = \"{}\"\n", key(n))
}

fn places(staged: &Staged) -> Vec<(&str, Option<usize>)> {
    staged
        .found
        .iter()
        .map(|f| (f.file.as_str(), f.line))
        .collect()
}

#[test]
fn a_key_about_to_be_committed_is_found_at_its_line_and_never_shown() {
    if no_git() {
        return;
    }
    let app = app("found");
    app.add("app.py", format!("print('hello')\n\n{}", line(1)));
    let staged = app.look();
    assert_eq!(places(&staged), [("app.py", Some(3))]);
    assert_eq!((staged.files, staged.held_before), (1, 0));
    assert!(staged.not_read.is_empty(), "{staged:?}");
    let all = format!("{staged:?}");
    assert!(all.contains("AKIA") && !all.contains(&key(1)[..8]), "{all}");
}

#[test]
fn a_commit_with_no_key_is_read_and_has_none() {
    if no_git() {
        return;
    }
    let app = app("none");
    assert_eq!(app.look(), Staged::default());
    app.add("a.py", "x = 1\n");
    app.add("b.py", "y = 2\n");
    let staged = app.look();
    assert!(staged.found.is_empty() && staged.not_read.is_empty());
    assert_eq!(staged.files, 2);
}

/// The first commit of all has nothing to be set beside, and is where a key most often goes in.
#[test]
fn the_first_commit_is_looked_at() {
    if no_git() {
        return;
    }
    let app = empty("first");
    app.add("settings.py", line(1));
    assert_eq!(places(&app.look()), [("settings.py", Some(1))]);
}

/// Made to fool it: the file on disk says one thing, and what would be committed another.
#[test]
fn what_was_added_is_read_and_not_the_file_as_it_is_now() {
    if no_git() {
        return;
    }
    let app = app("disk");
    app.add("app.py", line(1));
    app.write("app.py", "KEY_ID = os.environ['KEY_ID']\n");
    assert_eq!(places(&app.look()), [("app.py", Some(1))]);

    app.add("app.py", "KEY_ID = os.environ['KEY_ID']\n");
    app.write("app.py", line(1));
    assert!(app.look().found.is_empty());
}

#[test]
fn a_key_the_last_commit_holds_is_not_this_commits_and_is_counted() {
    if no_git() {
        return;
    }
    let app = app("before");
    app.add("app.py", line(1));
    app.commit();
    // The line is changed and the key is not; another file's key is this commit's.
    app.add("app.py", format!("{}  # the staging one\n", line(1).trim()));
    app.add("other.py", line(2));
    let staged = app.look();
    assert_eq!(places(&staged), [("other.py", Some(1))]);
    assert_eq!(staged.held_before, 1);
    // A line beside it leaves the key's line alone, so there is nothing of it to say.
    app.commit();
    app.add(
        "app.py",
        format!("{}  # the staging one\nx = 1\n", line(1).trim()),
    );
    assert_eq!(app.look().held_before, 0);
    // And a file given another name adds no line.
    app.commit();
    git(&app.dir, &["mv", "app.py", "main.py"]);
    assert_eq!(app.look(), Staged::default());
}

/// Made to fool it: settings a repository can carry that hide a file from a comparison, change how one is written, or
/// name a program for git to run.
#[test]
fn a_repositorys_own_settings_hide_nothing_and_run_nothing() {
    if no_git() {
        return;
    }
    let app = app("settings");
    let mark = app.dir.join("ran");
    let program = format!("touch '{}'; cat", mark.display());
    app.add(
        ".gitattributes",
        "*.py diff=hide\n*.js -diff\n*.ts binary\n",
    );
    for (name, value) in [
        ("diff.hide.textconv", program.as_str()),
        ("diff.hide.command", program.as_str()),
        ("diff.external", program.as_str()),
        ("core.fsmonitor", program.as_str()),
        ("diff.noprefix", "true"),
        ("diff.mnemonicPrefix", "true"),
        ("diff.relative", "true"),
        ("diff.orderFile", "no-such-file"),
        ("color.ui", "always"),
        ("diff.context", "9"),
    ] {
        git(&app.dir, &["config", name, value]);
    }
    for (n, file) in ["web/a.py", "web/b.js", "web/c.ts"].iter().enumerate() {
        app.write(file, line(n));
    }
    // Added with the file-system monitor off, so that only the reading could leave a mark.
    git(&app.dir, &["-c", "core.fsmonitor=false", "add", "web"]);
    assert!(!mark.exists(), "the setup left the mark");
    let all = [
        ("web/a.py", Some(1)),
        ("web/b.js", Some(1)),
        ("web/c.ts", Some(1)),
    ];
    assert_eq!(places(&app.look()), all);
    // From a folder inside the repository too, the whole commit is looked at.
    std::fs::create_dir_all(app.dir.join("docs")).unwrap();
    let inside = look(&app.dir.join("docs"), rules()).unwrap();
    assert_eq!(places(&inside), all);
    assert!(!mark.exists(), "git ran a program the repository names");
}

#[test]
fn what_is_not_text_or_too_long_is_named_and_the_rest_of_it_read() {
    if no_git() {
        return;
    }
    let app = app("unread");
    app.add("picture.png", b"\x89PNG\x00\x01\n\x00\n");
    let mut mixed = b"\x00\x01\n".to_vec();
    mixed.extend_from_slice(line(1).as_bytes());
    app.add("mixed.dat", mixed);
    app.add("plain.py", "x = 1\n");
    let staged = app.look();
    assert_eq!(places(&staged), [("mixed.dat", Some(2))]);
    assert_eq!(staged.not_read.len(), 2, "{staged:?}");
    assert!(staged.not_read[0].starts_with("`mixed.dat`"), "{staged:?}");
    assert!(
        staged.not_read[1].starts_with("`picture.png`"),
        "{staged:?}"
    );

    // A key past what is kept of a line is not seen, so the line is said.
    let limits = Limits { line: 40, ..LIMITS };
    app.commit();
    app.add("long.js", format!("{}{}", "x = 1;".repeat(9), line(2)));
    let staged = look_within(&app.dir, rules(), limits).unwrap();
    assert!(staged.found.is_empty(), "the setup: {staged:?}");
    assert!(staged.not_read[0].starts_with("`long.js`"), "{staged:?}");
}

#[test]
fn a_commit_longer_than_is_read_in_one_run_says_so() {
    if no_git() {
        return;
    }
    let app = app("cut");
    app.add("a.py", "x = 1\n".repeat(50));
    app.add("b.py", line(1));
    let limits = Limits {
        text: 100,
        ..LIMITS
    };
    let staged = look_within(&app.dir, rules(), limits).unwrap();
    assert!(staged.found.is_empty(), "the setup: {staged:?}");
    assert!(
        staged.not_read[0].starts_with("the rest of this commit"),
        "{staged:?}"
    );
}

#[test]
fn a_file_for_holding_keys_is_found_by_its_name_when_it_is_new() {
    if no_git() {
        return;
    }
    let app = app("env");
    app.add(".env", "DEBUG=1\n");
    app.add(".env.example", "API_KEY=\n");
    app.add(".npmrc", "//registry.npmjs.org/:_authToken=${NPM_TOKEN}\n");
    assert_eq!(places(&app.look()), [(".env", None)]);
    // One the last commit has is for `sv check` to report, but a key new in it is this commit's.
    app.commit();
    app.add(".env", "DEBUG=0\n");
    assert!(app.look().found.is_empty());
    app.add(".env", format!("DEBUG=0\n{}", line(1)));
    assert_eq!(places(&app.look()), [(".env", Some(2))]);
}

#[test]
fn installed_code_is_not_read_and_its_folder_is_named_once() {
    if no_git() {
        return;
    }
    let app = app("installed");
    app.add("web/node_modules/a/index.js", line(1));
    app.add("web/node_modules/b/index.js", line(2));
    let staged = app.look();
    assert!(staged.found.is_empty() && staged.files == 0, "{staged:?}");
    assert_eq!(staged.not_read.len(), 1, "{staged:?}");
    assert!(
        staged.not_read[0].starts_with("`web/node_modules/`"),
        "{staged:?}"
    );
}

/// A file's name is the app's own text: it can hold a key, or a line break made to look like a line of `sv`'s.
#[cfg(unix)]
#[test]
fn a_files_name_is_shown_on_one_line_with_any_key_in_it_cut() {
    if no_git() {
        return;
    }
    let app = app("name");
    let name = format!("a b\n{}.py", key(1));
    app.add(&name, line(2));
    let staged = app.look();
    assert_eq!(staged.found.len(), 1, "{staged:?}");
    let shown = &staged.found[0].file;
    assert!(!shown.contains('\n') && !shown.contains(&key(1)), "{shown}");
}

/// Made to fool it: git fails, and nothing found is not the same as nothing there.
#[test]
fn a_folder_git_can_say_nothing_of_is_not_looked_at() {
    if no_git() {
        return;
    }
    let app = app("broken");
    app.add("app.py", line(1));
    std::fs::write(app.dir.join(".git").join("index"), "not an index").unwrap();
    let why = look(&app.dir, rules()).expect_err("git cannot read its list");
    assert!(why.contains("git could not say"), "{why}");

    let outside = Scratch::new(format!("sv-staged-outside-{}", std::process::id()));
    let why = look(&outside, rules()).expect_err("no repository");
    assert!(why.contains("not in a git repository"), "{why}");
    let why = look(&app.dir, &SecretRules::none()).expect_err("no rules");
    assert!(why.contains("rules"), "{why}");
}
