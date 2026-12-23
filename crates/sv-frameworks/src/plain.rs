//! A file of the app's, read by its name: only when it is a plain file, and only up to a size (23 December 2026).
//!
//! The files `sv` walks to (`sv_scan::files`) are never read through a link and never past a size. The ones it opens
//! by name were: `stackvet.toml`, a package's manifest, a lockfile. In a folder somebody else prepared, `stackvet.toml`
//! as a named pipe left `sv check` waiting forever, as a link to `/dev/zero` it ran the computer out of memory, and
//! as a link to a file elsewhere it had a line of that file quoted in the error, each reproduced that day. These
//! take the place of `std::fs::read` and `std::fs::read_to_string` for such a file, with the same shape, so a
//! caller changes one name.

use std::io::{Error, ErrorKind, Read};
use std::path::Path;

/// The most a file read by name may hold: 32 megabytes, past any manifest or lockfile.
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;

fn refused(why: &str) -> Error {
    Error::new(ErrorKind::InvalidInput, why.to_owned())
}

/// Why the file at `path` was not read, when the reason is this module's own: it is a link, it is not a plain file,
/// or it is too large. `None` for a file read, and for any other fault (it is not there, it may not be opened).
pub fn refusal(error: &Error) -> Option<String> {
    (error.kind() == ErrorKind::InvalidInput && error.get_ref().is_some())
        .then(|| error.to_string())
}

/// The file's bytes, when it is a plain file of at most [`MAX_BYTES`].
pub fn read(path: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
    read_up_to(path.as_ref(), MAX_BYTES)
}

/// The file's text, when it is a plain file of at most [`MAX_BYTES`] and UTF-8.
pub fn read_to_string(path: impl AsRef<Path>) -> std::io::Result<String> {
    String::from_utf8(read(path)?)
        .map_err(|_| Error::new(ErrorKind::InvalidData, "the file is not UTF-8 text"))
}

/// The file's bytes, when it is a plain file of at most `most` bytes.
///
/// Looked at before it is opened, without following a link, so a named pipe is never opened (opening one waits for
/// a writer) and a link is never followed. Looked at again once open, and held to be the same file, so one swapped
/// in between the two is refused. Read through a counter, so a file that grows while it is read stops at the limit.
pub fn read_up_to(path: &Path, most: u64) -> std::io::Result<Vec<u8>> {
    let before = std::fs::symlink_metadata(path)?;
    let kind = before.file_type();
    if kind.is_symlink() {
        return Err(refused(
            "it is a link to another file, and a file read by its name is never read through a link",
        ));
    }
    if !kind.is_file() {
        return Err(refused("it is not a plain file"));
    }
    let too_large = || {
        refused(&format!(
            "it is larger than {} MB",
            most.div_ceil(1024 * 1024).max(1)
        ))
    };
    if before.len() > most {
        return Err(too_large());
    }
    let file = std::fs::File::open(path)?;
    let open = file.metadata()?;
    if !open.is_file() || !same_file(&before, &open) {
        return Err(refused(
            "it changed into something else while it was being opened",
        ));
    }
    let mut bytes = Vec::with_capacity(usize::try_from(open.len().min(most)).unwrap_or(0));
    file.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > most {
        return Err(too_large());
    }
    Ok(bytes)
}

#[cfg(unix)]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    a.dev() == b.dev() && a.ino() == b.ino()
}

/// Windows gives no file number without opening the file, so the two looks are held to agree on what kind of thing
/// it is and how large, which is what the first look was for.
#[cfg(not(unix))]
fn same_file(a: &std::fs::Metadata, b: &std::fs::Metadata) -> bool {
    a.file_type() == b.file_type() && a.len() == b.len()
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
