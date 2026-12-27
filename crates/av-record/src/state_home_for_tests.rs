//! The person's state folder, for this crate's tests that must find a record where `sv` and `av` keep it: the
//! setting that places it (`XDG_STATE_HOME`) is set to a folder of the test's own and put back, one test at a time.
//! Every test in this crate that reads a record by way of that setting holds one of these while it does, so no two
//! of them change it under each other.

use sv_frameworks::scratch::Scratch;

static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) struct StateHome {
    /// The folder this test's state folder is under (`state`, inside it). Removed when this is dropped.
    pub(crate) root: Scratch,
    before: Option<std::ffi::OsString>,
    _held: std::sync::MutexGuard<'static, ()>,
}

impl StateHome {
    pub(crate) fn new(name: &str) -> StateHome {
        let held = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        let root = Scratch::new_canonical(format!("av-state-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("state")).unwrap();
        let before = std::env::var_os("XDG_STATE_HOME");
        // SAFETY: set and put back under a lock every test that reads the setting takes.
        unsafe { std::env::set_var("XDG_STATE_HOME", root.join("state")) };
        StateHome {
            root,
            before,
            _held: held,
        }
    }
}

impl Drop for StateHome {
    fn drop(&mut self) {
        // SAFETY: as in `new`.
        match self.before.take() {
            Some(v) => unsafe { std::env::set_var("XDG_STATE_HOME", v) },
            None => unsafe { std::env::remove_var("XDG_STATE_HOME") },
        }
    }
}
