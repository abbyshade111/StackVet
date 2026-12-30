//! A file's lines, and the fingerprint of each one asked for, with what it takes worked out once for the file
//! (backlogs 0675 and 1038).
//!
//! A line's fingerprint counts the earlier lines that read the same and whose names were set by lines that read the same
//! (`reaching`). Worked out for one line at a time, each finding went through every earlier line like its own, and looked
//! above each of those again: a manifest of 5,300 lines with 676 findings took a debug build 88 seconds. Here the lines that
//! read the same are worked out together, the first time one of them is asked for, and where a name is set is looked up
//! once for the file. A file with one finding costs what that finding's own line takes, and no more.
//!
//! A person's recorded decisions are found by these fingerprints, so none may ever change: `review_line_search_tests.rs`
//! holds each to the one that is worked out a line at a time.

use super::{FINGERPRINT_V2, MOST_ASSIGNMENTS, assignment, names_in};
use std::collections::HashMap;
use std::rc::Rc;

#[derive(Default)]
pub(super) struct Lines {
    pub(super) text: Vec<String>,
    /// The lines that read the same, spaces around them aside, by what they say. Empty until a fingerprint is asked for.
    alike: HashMap<String, Vec<usize>>,
    /// For each name looked up, the lines that assign it, each with whether it adds to what the name held. Which they are
    /// does not depend on the line asking; only which of them are above it does.
    setting: HashMap<String, Vec<(usize, bool)>>,
    /// For each line worked out, what it says with the lines that reach it, and how many lines above it say the same.
    worked_out: HashMap<usize, (Rc<str>, usize)>,
}

impl Lines {
    pub(super) fn of(text: Vec<String>) -> Lines {
        Lines {
            text,
            ..Lines::default()
        }
    }

    /// The fingerprint of line `index` (from 0), under `rule` in `file`.
    pub(super) fn fingerprint(&mut self, rule: &str, file: &str, index: usize) -> String {
        use sha2::{Digest, Sha256};
        if !self.worked_out.contains_key(&index) {
            self.work_out(index);
        }
        let (says, occurrence) = &self.worked_out[&index];
        let digest = Sha256::digest(format!("v2\n{rule}\n{file}\n{says}\n{occurrence}").as_bytes());
        let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
        format!("{FINGERPRINT_V2}{hex}")
    }

    /// Works out line `index` and every line that reads the same.
    fn work_out(&mut self, index: usize) {
        if self.alike.is_empty() {
            for (i, line) in self.text.iter().enumerate() {
                self.alike
                    .entry(line.trim().to_owned())
                    .or_default()
                    .push(i);
            }
        }
        let what = self.text[index].trim();
        let names = names_in(what);
        for name in &names {
            if !self.setting.contains_key(*name) {
                self.setting
                    .insert((*name).to_owned(), set_on(&self.text, name));
            }
        }
        let mut seen: HashMap<Rc<str>, usize> = HashMap::new();
        for &at in &self.alike[what] {
            let mut reaching = Vec::new();
            for name in &names {
                let set = &self.setting[*name];
                let above = set.partition_point(|&(i, _)| i < at);
                let mut kept = 0;
                for &(i, adds_to) in set[..above].iter().rev() {
                    reaching.push(format!("{name}: {}", self.text[i].trim()));
                    kept += 1;
                    if !adds_to || kept == MOST_ASSIGNMENTS {
                        break;
                    }
                }
            }
            let says = format!("{what}\n{}\n{}", reaching.len(), reaching.join("\n"));
            // One copy for all the lines that say it, however many there are.
            let says = match seen.get_key_value(says.as_str()) {
                Some((held, _)) => Rc::clone(held),
                None => Rc::from(says),
            };
            let above = seen.entry(Rc::clone(&says)).or_insert(0);
            self.worked_out.insert(at, (says, *above));
            *above += 1;
        }
    }
}

/// The lines that assign `name`, in order, each with whether it adds to what the name held.
fn set_on(text: &[String], name: &str) -> Vec<(usize, bool)> {
    let Some(re) = assignment(name) else {
        return Vec::new();
    };
    text.iter()
        .enumerate()
        .filter(|(_, line)| line.contains(name))
        .filter_map(|(i, line)| re.captures(line).map(|m| (i, m.get(1).is_some())))
        .collect()
}
