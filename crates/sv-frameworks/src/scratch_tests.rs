//! The scratch-folder guard (backlog 0813): a folder made for a test goes when the test lets go of it, stays when the
//! test fails, and a folder kept for the whole run goes when the run ends.

use super::*;

/// A name no other test, run, or call shares.
fn unique(what: &str) -> String {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    format!("sv-scratch-guard-{what}-{}-{n}", std::process::id())
}

#[test]
fn a_folder_is_made_empty_and_removed_with_what_is_in_it_when_dropped() {
    let scratch = Scratch::new(unique("dropped"));
    let path = scratch.to_path_buf();
    assert!(path.is_dir(), "the setup: {} was made", path.display());
    assert_eq!(
        std::fs::read_dir(&path).unwrap().count(),
        0,
        "it starts empty"
    );
    std::fs::create_dir_all(scratch.join("inner/deeper")).unwrap();
    std::fs::write(scratch.join("inner/deeper/file"), "x").unwrap();
    assert!(
        path.join("inner/deeper/file").is_file(),
        "the setup: a file was written in it"
    );
    drop(scratch);
    assert!(
        !path.exists(),
        "{} is still there after the guard was dropped",
        path.display()
    );
}

#[test]
fn an_unmade_place_is_not_made_and_what_is_made_there_goes_with_it() {
    let unmade = Scratch::unmade(unique("unmade"));
    let path = unmade.to_path_buf();
    assert!(!path.exists(), "nothing is made at {}", path.display());
    std::fs::write(&path, "a file, not a folder").unwrap();
    assert!(path.is_file(), "the setup: a file was made at the place");
    drop(unmade);
    assert!(!path.exists(), "a file made at the place is removed too");
}

#[test]
fn two_guards_given_one_name_never_hold_one_place() {
    // A helper several tests call with one name: one test letting go must not take the others' folder.
    let name = unique("shared");
    let (first, second) = (Scratch::new(&name), Scratch::new(&name));
    assert_ne!(first.path(), second.path());
    std::fs::write(second.join("in-use"), "x").unwrap();
    drop(first);
    assert!(
        second.join("in-use").is_file(),
        "the other guard's folder went with the first"
    );
}

/// The variable that tells `holds_a_folder_in_a_child` it was started by the test below, and the name to use.
const HOLDER: &str = "SV_SCRATCH_HOLDER_CHILD";

#[test]
fn two_processes_given_one_name_hold_two_folders() {
    // Backlog 1071: each process counts from 0, so with nothing else in the name both took one place, and the second
    // to start emptied it under the first.
    use std::io::{BufRead, BufReader};
    let name = unique("processes");
    let start = || {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "scratch::tests::holds_a_folder_in_a_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(HOLDER, &name)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("the test binary runs again");
        let held = BufReader::new(child.stdout.as_mut().unwrap())
            .lines()
            .map_while(Result::ok)
            .find_map(|line| Some(PathBuf::from(line.split_once("holding ")?.1)));
        (child, held.expect("the child says what it holds"))
    };
    // The first still holds its folder when the second takes one, as in two runs side by side.
    let (mut first, one) = start();
    let (mut second, two) = start();
    let kept = one.join("in-use").is_file();
    for child in [&mut first, &mut second] {
        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
    }
    assert_ne!(one, two, "two processes were given one place");
    assert!(kept, "the second process emptied the first one's folder");
    assert!(!one.exists() && !two.exists(), "each removed its own");
}

/// Started only by the test above, which names the folder; run alone, as `--ignored` would, it does nothing.
#[test]
#[ignore = "run by two_processes_given_one_name_hold_two_folders, in a process of its own"]
fn holds_a_folder_in_a_child() {
    let Ok(name) = std::env::var(HOLDER) else {
        return;
    };
    let scratch = Scratch::new(name);
    std::fs::write(scratch.join("in-use"), "x").unwrap();
    println!("\nholding {}", scratch.display());
    // Until the test above has looked, and closes this.
    std::io::stdin().read_line(&mut String::new()).unwrap();
}

#[test]
fn a_failing_test_keeps_its_folder_to_be_read() {
    let (sent, got) = std::sync::mpsc::channel();
    let failed = std::thread::spawn(move || {
        let scratch = Scratch::new(unique("failing"));
        std::fs::write(scratch.join("what-failed"), "read me").unwrap();
        sent.send(scratch.to_path_buf()).unwrap();
        panic!("a test that fails, on purpose");
    })
    .join();
    let path = got
        .recv()
        .expect("the setup: the failing test made its folder");
    assert!(failed.is_err(), "the setup: the test thread failed");
    assert!(
        path.join("what-failed").is_file(),
        "{} was removed though its test failed",
        path.display()
    );
    std::fs::remove_dir_all(&path).unwrap();
}

#[test]
fn a_canonical_folder_names_its_real_place_and_is_removed_there() {
    let scratch = Scratch::new_canonical(unique("canonical"));
    let path = scratch.to_path_buf();
    assert_eq!(
        crate::paths::canonical(&path).unwrap(),
        path,
        "its name has no link left in it"
    );
    drop(scratch);
    assert!(!path.exists());
}

/// The variable that tells `removed_at_exit_in_a_child` it was started by the test below, and the name to use.
const CHILD: &str = "SV_SCRATCH_AT_EXIT_CHILD";

#[test]
fn a_folder_kept_for_the_whole_run_is_removed_when_the_run_ends() {
    // Run in a process of its own, so its end can be watched: this test binary, asked for the one test below.
    let name = unique("at-exit");
    let path = std::env::temp_dir().join(&name);
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "scratch::tests::removed_at_exit_in_a_child",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &name)
        .output()
        .expect("the test binary runs again");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "the child run failed: {said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        said.contains(&format!("made {}", path.display())),
        "the setup: the child made the folder and wrote in it: {said}"
    );
    assert!(
        !path.exists(),
        "{} is still there after the run that kept it ended",
        path.display()
    );
}

/// Started only by the test above, which names the folder; run alone, as `--ignored` would, it does nothing.
#[test]
#[ignore = "run by a_folder_kept_for_the_whole_run_is_removed_when_the_run_ends, in a process of its own"]
fn removed_at_exit_in_a_child() {
    let Ok(name) = std::env::var(CHILD) else {
        return;
    };
    let first = removed_at_exit(&name);
    std::fs::create_dir_all(first.join("keys")).unwrap();
    std::fs::write(first.join("keys/key"), "x").unwrap();
    let again = removed_at_exit(&name);
    assert_eq!(first, again, "the same name gives the same place");
    assert!(
        again.join("keys/key").is_file(),
        "a second call removed what the first one's folder held"
    );
    println!("made {}", first.display());
}
