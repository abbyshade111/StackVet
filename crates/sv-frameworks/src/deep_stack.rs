//! A stack deep enough for the deepest tree that is read (23 December 2026).
//!
//! `sv` and `cv` read a file's syntax tree with functions that call themselves once for each level of it, down to
//! `sv_yaml::depth::MAX_TREE_DEPTH` levels and no further. The stack a program starts with (eight megabytes, and two
//! on a thread it starts itself) was measured that day to hold between one and two thousand levels in a build made
//! for tests, which is no margin at all for a limit of a thousand. So the reading is done on a thread with the stack
//! below, which held more than eight times the limit when measured. The memory is only set aside as an address
//! range: a run that reads nothing deep uses none of it.

/// The stack for a thread that reads trees: 64 megabytes.
pub const SIZE: usize = 64 << 20;

/// The name of the thread a program's whole run is done on. `sv`'s panic hook tells the run's own thread from the
/// ones it starts by this name (`crates/sv-cli/src/crash.rs`), which is the name the system gives the first thread.
pub const MAIN: &str = "main";

/// Runs `work` on a thread named `name` with a stack of [`SIZE`] and waits for it. `Err` holds what the work
/// panicked with, as `std::panic::catch_unwind` would give it, so a caller that catches a panic at its top keeps
/// doing so; it is also what is returned, with the system's reason, when the thread could not be started.
pub fn run<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> std::thread::Result<T> {
    std::thread::Builder::new()
        .name(name.to_owned())
        .stack_size(SIZE)
        .spawn(work)
        .map_err(|e| Box::new(format!("the working thread could not be started: {e}")) as _)?
        .join()
}
