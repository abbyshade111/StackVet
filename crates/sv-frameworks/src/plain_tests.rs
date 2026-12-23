//! A file read by name is read only when it is a plain file within the size (23 December 2026).

use super::*;

fn scratch(test: &str) -> crate::scratch::Scratch {
    let dir = crate::scratch::Scratch::unmade(format!("sv-plain-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_plain_file_is_read_as_std_reads_it() {
    let dir = scratch("plain");
    std::fs::write(dir.join("a.toml"), "name = \"app\"\n").unwrap();
    assert_eq!(
        read_to_string(dir.join("a.toml")).unwrap(),
        "name = \"app\"\n"
    );
    assert_eq!(read(dir.join("a.toml")).unwrap(), b"name = \"app\"\n");
    // A file that is not there is still "not found", which callers tell apart from a refusal.
    let missing = read(dir.join("none.toml")).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert!(refusal(&missing).is_none());
    // Text that is not UTF-8 is refused as text and read as bytes.
    std::fs::write(dir.join("b.bin"), [0xff, 0xfe, 0x00]).unwrap();
    assert!(read_to_string(dir.join("b.bin")).is_err());
    assert_eq!(read(dir.join("b.bin")).unwrap().len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_over_the_size_is_refused_and_one_at_it_is_read() {
    let dir = scratch("size");
    std::fs::write(dir.join("at"), vec![b'a'; 1024]).unwrap();
    std::fs::write(dir.join("over"), vec![b'a'; 1025]).unwrap();
    assert_eq!(read_up_to(&dir.join("at"), 1024).unwrap().len(), 1024);
    let why = read_up_to(&dir.join("over"), 1024).unwrap_err();
    assert!(
        refusal(&why).is_some_and(|w| w.contains("larger than")),
        "{why}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_folder_is_refused() {
    let dir = scratch("folder");
    std::fs::create_dir_all(dir.join("stackvet.toml")).unwrap();
    let why = read(dir.join("stackvet.toml")).unwrap_err();
    assert!(
        refusal(&why).is_some_and(|w| w.contains("not a plain file")),
        "{why}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_link_is_refused_wherever_it_leads_and_what_it_leads_to_is_not_read() {
    let dir = scratch("link");
    std::fs::write(dir.join("elsewhere.txt"), "not the app's to quote\n").unwrap();
    for (name, target) in [
        ("to-a-file", dir.join("elsewhere.txt")),
        ("to-nothing", dir.join("gone")),
        ("to-zero", std::path::PathBuf::from("/dev/zero")),
    ] {
        std::os::unix::fs::symlink(&target, dir.join(name)).unwrap();
        let why = read_to_string(dir.join(name)).unwrap_err();
        let said = refusal(&why).unwrap_or_else(|| panic!("{name}: not a refusal: {why}"));
        assert!(said.contains("link"), "{name}: {said}");
        assert!(!said.contains("not the app's"), "{name}: {said}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_named_pipe_is_refused_without_being_opened() {
    let dir = scratch("pipe");
    let pipe = dir.join("stackvet.toml");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(
        made.is_ok_and(|s| s.success()),
        "the setup: mkfifo made the pipe"
    );
    // Opening a pipe with no writer waits forever, so the read is on a thread this test can give up on.
    let (send, receive) = std::sync::mpsc::channel();
    let at = pipe.clone();
    std::thread::spawn(move || {
        let _ = send.send(read(&at).map_err(|e| e.to_string()));
    });
    let answered = receive
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("reading a named pipe by name waited on it");
    assert!(
        answered.is_err_and(|why| why.contains("not a plain file")),
        "a named pipe was read"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn a_device_is_refused() {
    let why = read("/dev/zero").unwrap_err();
    assert!(refusal(&why).is_some(), "{why}");
}
