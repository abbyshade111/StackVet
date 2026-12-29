//! A file of the app's opened by its name is read only when it is a plain file, and up to a size (ADR-164): the
//! commands that read one before writing it, the dashboard, and the bundle (backlog 0986 and 0987).

use std::path::Path;
use std::process::{Output, Stdio};
use std::time::{Duration, Instant};
use sv_frameworks::scratch::Scratch;

fn app(name: &str) -> Scratch {
    let dir = Scratch::new(format!("sv-plain-{name}"));
    std::fs::create_dir_all(dir.join("app")).unwrap();
    std::fs::write(
        dir.join("app/stackvet.toml"),
        "manifest-version = 1\n[app]\nname = \"x\"\ndescription = \"a small app\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("app/app.py"), "print(1)\n").unwrap();
    dir
}

/// Runs `sv`, and fails when it is still running after a time no command here comes near.
fn sv(args: &[&str]) -> Output {
    let mut child = sv_cli::test_support::sv_command(env!("CARGO_BIN_EXE_sv"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let began = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if began.elapsed() > Duration::from_secs(60) {
            child.kill().ok();
            child.wait().ok();
            panic!("sv {args:?} is still waiting");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    child.wait_with_output().unwrap()
}

fn words(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[cfg(unix)]
fn pipe(path: &Path) {
    let made = std::process::Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo");
    assert!(made.success(), "the setup: a named pipe");
}

#[cfg(unix)]
#[test]
fn a_command_that_reads_a_file_before_writing_it_does_not_wait_on_a_pipe() {
    use std::os::unix::fs::FileTypeExt;
    for (command, file) in [
        ("rules", "AGENTS.md"),
        ("rules", "CLAUDE.md"),
        ("notes", "security-notes.md"),
    ] {
        let dir = app("written");
        let folder = dir.join("app");
        pipe(&folder.join(file));
        let out = sv(&[command, folder.to_str().unwrap()]);
        let said = words(&out);
        assert!(said.contains(file), "{command}: {said}");
        assert!(said.contains("not a plain file"), "{command}: {said}");
        let there = std::fs::symlink_metadata(folder.join(file)).unwrap();
        assert!(
            there.file_type().is_fifo(),
            "{command}: it was written over"
        );
    }
}

#[cfg(unix)]
#[test]
fn the_dashboard_waits_on_neither_a_report_nor_its_own_page() {
    let dir = app("dashboard");
    let (folder, page) = (dir.join("app"), dir.join("page.html"));
    std::fs::create_dir_all(folder.join("stackvet-report")).unwrap();
    pipe(&folder.join("stackvet-report/report.json"));
    let asked = [
        "dashboard",
        folder.to_str().unwrap(),
        "--out",
        page.to_str().unwrap(),
    ];
    let out = sv(&asked);
    assert!(out.status.success(), "{}", words(&out));
    let written = std::fs::read_to_string(&page).unwrap();
    assert!(
        written.contains("was not read: it is not a plain file"),
        "the page says why the app has nothing on it"
    );
    std::fs::remove_file(&page).unwrap();
    pipe(&page);
    let out = sv(&asked);
    assert!(!out.status.success());
    assert!(
        words(&out).contains("was not written by sv dashboard"),
        "{}",
        words(&out)
    );
}

#[test]
fn a_bundle_leaves_out_a_video_past_what_is_read_of_one_file_and_says_so() {
    let dir = app("bundle");
    let folder = dir.join("app");
    for (name, size) in [("long.mp4", 33 << 20), ("short.mp4", 1 << 20)] {
        let path = folder.join(name);
        std::fs::write(&path, b"\0\0\0\x18ftypmp42\xff\xfe\0\0").unwrap();
        // For writing and not for appending: Windows gives no length to a file opened to append.
        let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_len(size).unwrap();
    }
    let zip = dir.join("out.zip");
    let out = sv(&[
        "bundle",
        folder.to_str().unwrap(),
        "--out",
        zip.to_str().unwrap(),
    ]);
    assert!(out.status.success(), "{}", words(&out));
    let listed = std::process::Command::new("python3")
        .args(["-I", "-c"])
        .arg(
            "import sys, zipfile\nz = zipfile.ZipFile(sys.argv[1])\nprint('\\n'.join(z.namelist()))\n\
             print(z.read('app/BUNDLE.json').decode())\nprint(z.read('app/README.txt').decode())",
        )
        .arg(&zip)
        .output()
        .expect("python3 is needed to read the zip back");
    let listed = words(&listed);
    assert!(listed.contains("app/app/short.mp4"), "{listed}");
    assert!(!listed.contains("app/app/long.mp4"), "{listed}");
    // The listing and the page for a person each say it, with the reason.
    assert_eq!(
        listed.matches("it is larger than 32 MB").count(),
        2,
        "{listed}"
    );
}
