//! A scratch folder for a test, removed when the test is done with it (backlog 0813). Not part of `sv`: no code
//! outside a test calls it. It is here, in the crate every other crate of the workspace is built on, so one guard
//! serves the tests of all of them.
//!
//! The tests used to make their folders in the system's temporary folder and leave most of them there: on the owner's
//! Mac on 13 December 2026 that folder held 114,236 of them, 10.8 GB, from four days of runs. A [`Scratch`] removes its
//! folder when it goes out of scope, so a test that passes leaves nothing behind, whichever way it returns.
//!
//! **A failing test keeps its folder, on purpose:** when the guard is dropped while its thread is panicking (a failed
//! `assert!`, an `unwrap` on an error), it leaves the folder in place and prints where it is on the test's error
//! output, which the test harness shows beside the failure, so the files can be read.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// The first part of every scratch folder's name the tests make, by crate family: `sv-`, `av-`, or `cv-`. The test that
/// holds the workspace to this guard counts what is left behind under these names (`scratch_tests.rs`).
pub const PREFIXES: [&str; 3] = ["sv-", "av-", "cv-"];

/// A folder under the system's temporary folder that is removed when this value is dropped, unless the thread is
/// panicking (see the module's comment). It reads as a [`Path`] wherever one is wanted (`dir.join(..)`, `&dir`), and
/// [`Scratch::path`] gives it by name. No two guards hold one place, in one process or in two (backlog 1071).
#[derive(Debug, PartialEq, Eq)]
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// A folder under the system's temporary folder named `name`, this process's number, and a count, made and empty.
    /// The count goes up on every call in this process, so no two guards ever hold one place: a helper several tests
    /// call with one name used to share its folder between them, harmlessly while nothing removed it, and a guard
    /// dropped by one test would have taken the folder from under the others. The process's number does the same
    /// between two test runs at once, each of which counts from 0 (backlog 1071).
    pub fn new(name: impl AsRef<Path>) -> Scratch {
        let scratch = Scratch::unmade(name);
        std::fs::create_dir_all(&scratch.path).expect("a scratch folder can be made");
        scratch
    }

    /// The folder `name` under the system's temporary folder, made and empty, named by its real place
    /// (`crate::paths::canonical`: no link in it, as on macOS, where `/var` is a link to `/private/var`), for a test that
    /// compares it with a place `sv` gives.
    pub fn new_canonical(name: impl AsRef<Path>) -> Scratch {
        let mut scratch = Scratch::new(name);
        scratch.path = crate::paths::canonical(&scratch.path)
            .expect("a scratch folder just made has a real place");
        scratch
    }

    /// The place `name` and its numbers (as [`Scratch::new`] names it) under the system's temporary folder, with
    /// nothing made: for a test that makes the folder itself, or that wants a place that is not there yet. Anything an
    /// earlier process of the same number left at the place is removed first. Whatever is there when this value is dropped, a folder or a file,
    /// is removed then.
    pub fn unmade(name: impl AsRef<Path>) -> Scratch {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let mut numbered = name.as_ref().as_os_str().to_owned();
        let count = NEXT.fetch_add(1, Ordering::Relaxed);
        numbered.push(format!("-{}-{count}", std::process::id()));
        let path = std::env::temp_dir().join(numbered);
        remove(&path);
        Scratch { path }
    }

    /// The folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The folder, by the name a `PathBuf` gives it, so code written for one reads the same.
    pub fn as_path(&self) -> &Path {
        &self.path
    }
}

/// The place `name` under the system's temporary folder, for a folder a test process keeps for as long as it runs and
/// shares between its tests (the review-key folder `sv_check::seal::key_folder_for_tests` holds in a `static`, which
/// is never dropped): removed when the process exits, whether its tests passed or not. Called again with the same
/// name in the same process, it gives the same place and removes nothing; the first call removes what an earlier run
/// left there. Nothing is made.
pub fn removed_at_exit(name: impl AsRef<Path>) -> PathBuf {
    use std::sync::Mutex;
    static AT_EXIT: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    extern "C" fn remove_all() {
        if let Ok(paths) = AT_EXIT.lock() {
            paths.iter().for_each(|path| remove(path));
        }
    }
    let path = std::env::temp_dir().join(name);
    let mut paths = AT_EXIT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if !paths.contains(&path) {
        if paths.is_empty() {
            unsafe extern "C" {
                fn atexit(callback: extern "C" fn()) -> std::ffi::c_int;
            }
            // SAFETY: `atexit` is the C library's own, which every Rust program on these systems links, and the
            // callback it is given is a plain function that touches nothing but this module's `static`. The test
            // harness ends by returning from `main` or by `std::process::exit`, and both run it.
            let registered = unsafe { atexit(remove_all) };
            assert_eq!(
                registered, 0,
                "a folder can be set to be removed when the tests end"
            );
        }
        remove(&path);
        paths.push(path.clone());
    }
    path
}

/// Removes whatever is at `path`, a folder or a file, and says nothing when nothing is there.
fn remove(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => {
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if std::thread::panicking() {
            if self.path.exists() {
                // For whoever runs the test that is failing: nothing else ever reads this.
                #[allow(clippy::print_stderr)]
                {
                    eprintln!(
                        "the failing test's scratch folder is kept, to be read: {}",
                        self.path.display()
                    );
                }
            }
            return;
        }
        remove(&self.path);
    }
}

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<OsStr> for Scratch {
    fn as_ref(&self) -> &OsStr {
        self.path.as_os_str()
    }
}

/// Written as its path, as a `PathBuf` is, for a test that puts the folder into the JSON it hands `sv`.
impl serde::Serialize for Scratch {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.path.serialize(serializer)
    }
}

#[cfg(test)]
#[path = "scratch_tests.rs"]
mod tests;
