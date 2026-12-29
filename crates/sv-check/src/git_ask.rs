//! One question put to git, which always comes to an end (backlog 0879).
//!
//! Git opens the files in a repository's `.git` folder by name, and one that is a named pipe keeps it waiting for
//! somebody to write into it: `.git/HEAD`, `config`, `index`, `packed-refs`, `shallow`, and seven more were tried on
//! 29 December 2026, and each hung `sv check` and `av report` for good. One that is a link to `/dev/zero` never comes
//! to its end either. Nothing in an ordinary repository is either of those, so a repository that holds one is not asked
//! about at all. Behind that stands a limit on time, for whatever else keeps git from answering: when it is reached git
//! is stopped, and the folder is not asked about again in this run.
//!
//! No answer is said as no answer: what asked says git could not say, never that there was nothing to find.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant};

/// The longest one question is waited for. Long, because the whole history of a large repository is a slow read, and a
/// limit met on an honest one would leave a check unanswered.
const LONGEST: Duration = Duration::from_secs(600);

/// The folders git gave no answer about within the limit.
static GAVE_UP: LazyLock<Mutex<BTreeSet<PathBuf>>> = LazyLock::new(Mutex::default);

fn gave_up() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    GAVE_UP.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Why git is not asked about this folder, as the end of a sentence: `None` when it is, or was and answered.
pub fn not_asked(app_dir: &Path) -> Option<String> {
    if gave_up().contains(app_dir) {
        return Some(format!(
            "git gave no answer about this folder within {} minutes and was stopped",
            LONGEST.as_secs() / 60
        ));
    }
    let name = never_ends(app_dir)?;
    Some(format!(
        "`{}` is a named pipe or a device, which git would wait on for good, so git was not asked",
        name.display()
    ))
}

/// A `git` command and the folder it asks about.
pub(super) struct Git {
    command: Command,
    app_dir: PathBuf,
    longest: Duration,
    input: Option<String>,
}

/// What git answered.
pub(super) struct Answer {
    pub(super) status: ExitStatus,
    pub(super) stdout: Vec<u8>,
}

impl Git {
    pub(super) fn new(command: Command, app_dir: &Path) -> Git {
        Git {
            command,
            app_dir: app_dir.to_owned(),
            longest: LONGEST,
            input: None,
        }
    }

    pub(super) fn arg(&mut self, arg: impl AsRef<OsStr>) -> &mut Git {
        self.command.arg(arg);
        self
    }

    pub(super) fn args<A: AsRef<OsStr>>(&mut self, args: impl IntoIterator<Item = A>) -> &mut Git {
        self.command.args(args);
        self
    }

    /// A line or two given to git on its input, which is otherwise empty.
    pub(super) fn told(&mut self, input: String) -> &mut Git {
        self.input = Some(input);
        self
    }

    /// The whole answer: `None` when git could not be started, or did not come to an end.
    pub(super) fn answer(&mut self) -> Option<Answer> {
        let mut reading = self.read()?;
        let (send, whole) = mpsc::channel();
        let mut out = reading.out.take()?;
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let read = out.read_to_end(&mut bytes).map(|_| bytes);
            // Nobody is there to take it once the time is up.
            let _ = send.send(read);
        });
        let stdout = whole.recv_timeout(self.longest).ok();
        if stdout.is_none() {
            gave_up().insert(self.app_dir.clone());
        }
        let status = reading.end(stdout.is_none())?;
        Some(Answer {
            status,
            stdout: stdout?.ok()?,
        })
    }

    /// Starts git for its answer to be read as it comes.
    pub(super) fn read(&mut self) -> Option<Reading> {
        if not_asked(&self.app_dir).is_some() {
            return None;
        }
        if self.input.is_some() {
            self.command.stdin(Stdio::piped());
        }
        let mut child = self
            .command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        if let (Some(input), Some(mut stdin)) = (&self.input, child.stdin.take()) {
            // Dropped after the write, so git sees the end of its input. Git that has already stopped reads none of it,
            // and how it ended says so.
            stdin.write_all(input.as_bytes()).ok();
        }
        let out = child.stdout.take();
        Some(Reading {
            child: Arc::new(Mutex::new(child)),
            out,
            app_dir: self.app_dir.clone(),
            longest: self.longest,
        })
    }

    #[cfg(test)]
    pub(super) fn for_at_most(&mut self, longest: Duration) -> &mut Git {
        self.longest = longest;
        self
    }
}

/// Git, giving its answer.
pub(super) struct Reading {
    child: Arc<Mutex<Child>>,
    out: Option<ChildStdout>,
    app_dir: PathBuf,
    longest: Duration,
}

impl Reading {
    /// What git writes, for as long as it goes on writing: when nothing more has come for the limit's length, git is
    /// stopped, which ends the answer, and [`Reading::end`] then says it did not end well.
    pub(super) fn as_it_comes(&mut self) -> Option<Coming> {
        let out = self.out.take()?;
        let read = Arc::new(AtomicU64::new(0));
        let (stop, stopped) = mpsc::channel::<()>();
        let (child, seen, longest) = (self.child.clone(), read.clone(), self.longest);
        let app_dir = self.app_dir.clone();
        std::thread::spawn(move || {
            let (mut last, mut since) = (0, Instant::now());
            let look = Duration::from_secs(1).min(longest / 4);
            while let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(look) {
                let now = seen.load(Ordering::Relaxed);
                if now != last {
                    (last, since) = (now, Instant::now());
                } else if since.elapsed() >= longest {
                    gave_up().insert(app_dir);
                    let mut child = child.lock().unwrap_or_else(PoisonError::into_inner);
                    child.kill().ok();
                    return;
                }
            }
        });
        Some(Coming {
            out,
            read,
            _stop: stop,
        })
    }

    /// How git ended, stopped first when nothing more is wanted of it.
    pub(super) fn end(&mut self, stop: bool) -> Option<ExitStatus> {
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        if stop {
            child.kill().ok();
        }
        child.wait().ok()
    }
}

/// Git's output, counted as it is read. The watch over it ends when this is dropped.
pub(super) struct Coming {
    out: ChildStdout,
    read: Arc<AtomicU64>,
    _stop: mpsc::Sender<()>,
}

impl Read for Coming {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let n = self.out.read(into)?;
        self.read.fetch_add(1, Ordering::Relaxed);
        Ok(n)
    }
}

/// How many files and folders of a `.git` folder are looked at, and how deep. A repository with more than this is still
/// asked about, under the limit on time.
const MOST_LOOKED_AT: usize = 20_000;
const DEEPEST: usize = 12;

/// The first file git could read about the repository `app_dir` is in that never comes to an end, named from `app_dir`
/// where it is inside it.
fn never_ends(app_dir: &Path) -> Option<PathBuf> {
    let (at, git) = app_dir
        .ancestors()
        .map(|folder| (folder, folder.join(".git")))
        .find(|(_, git)| std::fs::symlink_metadata(git).is_ok())?;
    let named = |found: PathBuf| match found.strip_prefix(at) {
        Ok(inside) => inside.to_owned(),
        Err(_) => found,
    };
    if has_no_end(&git) {
        return Some(named(git));
    }
    // In a worktree or a submodule `.git` is a file that names the folder, and that folder may name another that holds
    // what they share.
    let folder = if git.is_file() {
        at.join(named_in(&git)?.strip_prefix("gitdir:")?.trim())
    } else {
        git
    };
    let mut left = MOST_LOOKED_AT;
    if let Some(found) = within(&folder, 0, &mut left) {
        return Some(named(found));
    }
    let shared = folder.join(named_in(&folder.join("commondir"))?.trim());
    within(&shared, 0, &mut left).map(named)
}

/// The text of a small file that names a folder.
fn named_in(file: &Path) -> Option<String> {
    let mut text = String::new();
    let open = std::fs::File::open(file).ok()?;
    if !open.metadata().ok()?.is_file() {
        return None;
    }
    open.take(8192).read_to_string(&mut text).ok()?;
    Some(text)
}

fn within(folder: &Path, depth: usize, left: &mut usize) -> Option<PathBuf> {
    // A commit's or a file's own bytes are kept under two letters of its name, thousands to a large repository.
    let bytes = |name: &OsStr| name.len() == 2 && folder.ends_with("objects");
    for entry in std::fs::read_dir(folder).ok()?.flatten() {
        if *left == 0 {
            return None;
        }
        *left -= 1;
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if depth < DEEPEST
                && !bytes(&entry.file_name())
                && let Some(found) = within(&path, depth + 1, left)
            {
                return Some(found);
            }
        } else if !kind.is_file() && has_no_end(&path) {
            return Some(path);
        }
    }
    None
}

/// Whether reading what is at `path`, through any link, waits for somebody or goes on without end.
#[cfg(unix)]
fn has_no_end(path: &Path) -> bool {
    use std::os::unix::fs::FileTypeExt as _;
    std::fs::metadata(path).is_ok_and(|m| {
        let kind = m.file_type();
        // `/dev/null` is a device too, and one that ends at once: people link a file there to empty it.
        kind.is_fifo()
            || kind.is_block_device()
            || (kind.is_char_device()
                && sv_frameworks::paths::canonical(path).is_ok_and(|p| p != Path::new("/dev/null")))
    })
}

#[cfg(not(unix))]
fn has_no_end(_: &Path) -> bool {
    false
}
