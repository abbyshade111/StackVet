//! What a report folder holds that `sv` does not write there. A folder is left out as a report of `sv`'s only while
//! this finds nothing (deep review H6), and when it finds something the report names it (backlog 0842), so the two can
//! never disagree: there is one reading, and "holds nothing else" is that reading coming back empty.

use super::REPORT_FOLDER_NAMES;
use std::path::Path;

/// A folder that carries `sv`'s report marker, or has its report folder's name, and was read as the app's own code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadAsTheApp {
    /// The folder, from the app's root.
    pub folder: String,
    /// What it holds that `sv` does not write there, in the order of their names: each a path from the folder, and
    /// what it is where it is not an ordinary file. Empty when the folder could not be looked through.
    pub holds: Vec<String>,
}

impl ReadAsTheApp {
    /// What the folder holds, for a sentence after "holds": three at most, then how many more.
    pub fn said(&self) -> String {
        if self.holds.is_empty() {
            return "what sv could not look through".to_owned();
        }
        let mut shown: Vec<String> = self.holds.iter().take(3).cloned().collect();
        if self.holds.len() > 3 {
            shown.push(format!("{} more", self.holds.len() - 3));
        }
        match shown.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, [one])) => format!("{one} and {last}"),
            Some((last, rest)) => format!("{}, and {last}", rest.join(", ")),
            None => String::new(),
        }
    }
}

/// Every entry of `dir` that is not one of the names `sv` writes, compared without regard to capitals, as a plain
/// file, or a folder that holds no file and no link at any depth. An empty folder holds nothing to hide, and other
/// programs leave them where they run: the Claude Code app left an empty `.claude/.cc-writes/` in a report folder, and
/// the report was then read as the app's code (backlog 0842). A folder holding anything at all, whatever its name,
/// still makes the report the app's own, and is named by the first thing in it. `None` when `dir` cannot be read.
pub(super) fn not_svs(dir: &Path) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        match entry.file_type() {
            Ok(k) if k.is_file() => {
                let low = name.to_lowercase();
                if !REPORT_FOLDER_NAMES.iter().any(|n| n.to_lowercase() == low) {
                    found.push(format!("`{name}`"));
                }
            }
            Ok(k) if k.is_dir() => found.extend(first_in(&entry.path(), &name, 0)),
            Ok(k) if k.is_symlink() => found.push(format!("`{name}` (a link)")),
            _ => found.push(format!("`{name}` (not an ordinary file)")),
        }
    }
    found.sort();
    Some(found)
}

/// How deep `first_in` looks before it stops and says the folder may hold something.
const EMPTY_DEPTH: usize = 16;

/// The first file, link, or anything else in the folder `dir`, at any depth, `shown` being its path from the report
/// folder. `None` for a folder of nothing but folders, each as empty. A folder it cannot read, or one nested past
/// `EMPTY_DEPTH`, is taken to hold something, and is named itself.
fn first_in(dir: &Path, shown: &str, depth: usize) -> Option<String> {
    let unread = || Some(format!("`{shown}/` (a folder sv could not look through)"));
    if depth >= EMPTY_DEPTH {
        return unread();
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return unread();
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(std::fs::DirEntry::file_name);
    entries.iter().find_map(|entry| {
        let shown = format!("{shown}/{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(k) if k.is_dir() => first_in(&entry.path(), &shown, depth + 1),
            Ok(k) if k.is_file() => Some(format!("`{shown}`")),
            Ok(k) if k.is_symlink() => Some(format!("`{shown}` (a link)")),
            _ => Some(format!("`{shown}` (not an ordinary file)")),
        }
    })
}
