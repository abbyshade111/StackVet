//! Shared by the tests that hold a document's dated changes to the release that first has them (backlogs 0819, 0830).

pub const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub fn version(text: &str) -> Option<(u32, u32, u32)> {
    let mut parts = text.split('.').map(|p| p.parse::<u32>().ok());
    let v = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(v)
}

/// What is wrong with the release each dated change in `text` names, with `current` the version in `Cargo.toml` and
/// `program` the release's program as the text names it (`sv`, `av`); and how many dated changes were read.
pub fn problems(text: &str, current: &str, program: &str) -> (Vec<String>, usize) {
    let current = version(current).expect("Cargo.toml's version reads");
    let words: Vec<&str> = text.split(' ').collect();
    let (mut wrong, mut dated) = (Vec::new(), 0);
    for at in 0..words.len().saturating_sub(4) {
        let year = words[at + 3].trim_end_matches([',', '.']);
        if !words[at].eq_ignore_ascii_case("since")
            || words[at + 1].parse::<u32>().is_err()
            || !MONTHS.contains(&words[at + 2])
            || year.len() != 4
            || year.parse::<u32>().is_err()
        {
            continue;
        }
        dated += 1;
        let date = words[at + 1..=at + 3].join(" ");
        let date = date.trim_end_matches([',', '.']);
        let after = words[at + 4..].join(" ");
        let named = if let Some(rest) = after.strip_prefix(format!("(first in {program} ").as_str())
        {
            rest.split(')').next().and_then(version).map(|v| (v, true))
        } else if let Some(rest) = after.strip_prefix(format!("(after {program} ").as_str()) {
            rest.split(':').next().and_then(version).map(|v| (v, false))
        } else {
            None
        };
        match named {
            None => wrong.push(format!(
                "\"since {date}\" names no release: follow it with \"(first in {program} X.Y.Z)\", or \"(after {program} X.Y.Z: in a \
                 copy built from `main`, in no release yet)\" with X.Y.Z the newest release"
            )),
            Some((v, true)) if v > current => wrong.push(format!(
                "\"since {date}\" says it is first in {program} {}.{}.{}, past the version in Cargo.toml",
                v.0, v.1, v.2
            )),
            Some((v, false)) if v != current => wrong.push(format!(
                "\"since {date}\" says it is after {program} {}.{}.{}, but Cargo.toml's version is now {}.{}.{}: a release \
                 after it is being cut, so say \"(first in {program} {}.{}.{})\" if this is in it",
                v.0, v.1, v.2, current.0, current.1, current.2, current.0, current.1, current.2
            )),
            Some(_) => {}
        }
    }
    (wrong, dated)
}
