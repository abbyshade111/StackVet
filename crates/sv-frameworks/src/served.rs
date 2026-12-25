//! What `sv mcp` and `cv mcp` share: how one request is read from standard input, and which folders are too wide to
//! serve. Each was `sv mcp`'s own until `cv` got a server (backlog 0898), and is here word for word, so the two
//! servers cannot come to differ in either.

use std::io::BufRead;
use std::path::Path;

/// One line of input, as `serve` reads it.
pub enum Request {
    Line(String),
    TooLong,
    NotText,
    End,
}

/// Reads up to the next newline, keeping at most `max` bytes. A longer line is read to its end and
/// thrown away, so the next request starts where it should.
pub fn read_request(input: &mut impl BufRead, max: usize) -> std::io::Result<Request> {
    let mut kept = Vec::new();
    let mut too_long = false;
    let mut read_any = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            break;
        }
        read_any = true;
        let (chunk, ends_line) = match available.iter().position(|&b| b == b'\n') {
            Some(at) => (&available[..at], true),
            None => (available, false),
        };
        if kept.len() + chunk.len() > max {
            too_long = true;
        } else {
            kept.extend_from_slice(chunk);
        }
        let used = chunk.len() + usize::from(ends_line);
        input.consume(used);
        if ends_line {
            break;
        }
    }
    if !read_any {
        return Ok(Request::End);
    }
    if too_long {
        return Ok(Request::TooLong);
    }
    Ok(match String::from_utf8(kept) {
        Ok(line) => Request::Line(line),
        Err(_) => Request::NotText,
    })
}

/// Why a root is too wide to serve, if it is: the whole computer, the whole home folder, or any
/// folder that holds the home folder (`/home`, `/Users`), where an AI tool talked into it could read
/// keys, mail, and every other project, other people's included. `sv mcp` with no `--root` serves
/// the folder it was started in, which is often the home folder (BACKLOG, "Hardening the MCP
/// server", item 5). Until 5 October 2026 only `/` and the home folder itself were refused (R10 of
/// the deep review). Both are canonical paths. With no home folder known, a folder just below the
/// top, such as `/home`, is refused too, since it is where home folders are kept.
pub fn too_wide(root: &Path, home: Option<&Path>) -> Option<&'static str> {
    if root.parent().is_none() {
        return Some("it is the top of the computer's files");
    }
    match home {
        Some(home) if home == root => {
            Some("it is your whole home folder, where your keys and other projects are")
        }
        Some(home) if home.starts_with(root) => Some(
            "it holds your home folder, and so your keys and other projects, and other people's \
             home folders too",
        ),
        None if root.parent().is_some_and(|p| p.parent().is_none()) => Some(
            "it is a folder at the top of the computer's files, where home folders are kept, and \
             this computer's home folder could not be found to tell it apart",
        ),
        _ => None,
    }
}
