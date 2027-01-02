//! Text damaged on purpose, and given to the readers, for the tests of `sv`, `cv`, and `av` (backlog 0880, ADR-077).
//! Not part of any of them: no code outside a test calls it, as with `hostile.rs` beside it.
//!
//! The text to damage is what the tests already hold: every piece of text written in a crate's test files, and every
//! file name there, so a new check's own tests feed this with nothing added here. Each run is the same as the last one
//! of the same code, since the damage follows from the text itself: a test that fails here fails again. To look
//! further, `SV_DAMAGE_SECONDS=60 cargo test -p cv-rules --test damaged_text` goes on for a minute with new damage
//! each round, and `SV_DAMAGE_ROUND` says which round to begin at.

//!
//! A search belongs in a test file of its own (`crates/<crate>/tests/damaged_text.rs`), which Cargo makes a program of:
//! it takes every crash in the program for one of its own, so a test beside it that crashes on purpose would fail it.

use crate::scratch::Scratch;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::time::{Duration, Instant};

/// What breaks a reader more often than letters picked at random: what opens, closes, quotes, or parts something, and
/// letters that take more than one byte or change length when their case does.
const ODD: [&str; 60] = [
    "\"",
    "'",
    "{",
    "}",
    "${",
    "$",
    "[",
    "]",
    "\\",
    ":",
    ",",
    "\n",
    "é",
    "\u{1f511}",
    "..",
    "-",
    "--",
    " ",
    "\t",
    "/",
    "//",
    "#",
    "|",
    "||",
    "&&",
    ";",
    "(",
    ")",
    "=",
    "@",
    "`",
    "<<",
    "<<EOF",
    "{{",
    "}}",
    "${x:-",
    "%",
    "*",
    "\r\n",
    "\r",
    "0",
    "-1",
    "99999999999999999999",
    "!",
    "~",
    ">",
    "<",
    "\u{feff}",
    "\u{a0}",
    "\\\n",
    "\"\"\"",
    "'''",
    "/*",
    "*/",
    "null",
    "&a",
    "*a",
    "---\n",
    "İ",
    "ß",
];

/// How long one reading may take. Each is done in well under a second; the rest is for a busy computer.
const LONGEST: Duration = Duration::from_secs(120);

/// Numbers that look picked at random and are the same each time for the same seed.
pub struct Dice(u64);

impl Dice {
    /// The dice for one text, and for one round of damage to it.
    pub fn of(seed: &str, round: usize) -> Dice {
        // FNV-1a, written out: the standard library's hash may change from one Rust to the next.
        let mixed = (seed.bytes().chain(round.to_le_bytes()))
            .fold(0xcbf2_9ce4_8422_2325, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            });
        Dice(mixed | 1)
    }

    /// A number below `most`, or 0 where there is none.
    pub fn below(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 33).unwrap_or(0) % most.max(1)
    }

    fn pick<'a, T: ?Sized>(&mut self, from: &[&'a T]) -> Option<&'a T> {
        from.get(self.below(from.len())).copied()
    }
}

/// Letters of two, three, and four bytes: where one lands beside what a reader steps over by a fixed number of bytes,
/// the reader ends inside it (backlog 0883).
const LONG: [char; 4] = ['é', 'ß', '’', '\u{1f511}'];

/// `text` with something wrong in it. A quarter of the time it stops in the middle, as a file being written does, and a
/// quarter of the time one letter in it is from [`LONG`]: every crash found in these readers by 1 January 2027 came
/// from one of the two. Otherwise one to four other things are done to it.
pub fn damaged(dice: &mut Dice, text: &str, other: &str) -> String {
    let mut letters: Vec<char> = text.chars().collect();
    match dice.below(4) {
        0 => letters.truncate(a_place(dice, &letters)),
        1 => swap_for_a_long_one(dice, &mut letters),
        _ => {
            for _ in 0..1 + dice.below(4) {
                damage_once(dice, &mut letters, other);
            }
        }
    }
    letters.into_iter().collect()
}

/// A place in the text: half the time beside a mark that parts one word from the next, where a reader decides what
/// comes.
fn a_place(dice: &mut Dice, letters: &[char]) -> usize {
    let at = dice.below(letters.len() + 1);
    if dice.below(2) == 0 {
        return at;
    }
    let mut marks = (letters.iter().enumerate().skip(at))
        .filter(|(_, c)| !c.is_alphanumeric() && **c != ' ')
        .map(|(mark, _)| mark);
    marks.next().map_or(at, |mark| mark + dice.below(2))
}

fn swap_for_a_long_one(dice: &mut Dice, letters: &mut [char]) {
    let at = a_place(dice, letters);
    let long = LONG.get(dice.below(LONG.len()));
    if let (Some(letter), Some(long)) = (letters.get_mut(at), long) {
        *letter = *long;
    }
}

/// A part taken out, doubled, or swapped for a part of `other`, or something from [`ODD`] put in.
fn damage_once(dice: &mut Dice, letters: &mut Vec<char>, other: &str) {
    let at = a_place(dice, letters);
    let long = match dice.below(4) {
        0 => 1,
        1 => 1 + dice.below(4),
        2 => 1 + dice.below(20),
        _ => 1 + dice.below(letters.len() / 3 + 1),
    };
    let to = (at + long).min(letters.len());
    let odd: Vec<char> = dice.pick(&ODD).unwrap_or_default().chars().collect();
    match dice.below(8) {
        0 | 1 => drop(letters.drain(at..to)),
        2..=4 => {
            let times = if dice.below(6) == 0 { 3 } else { 1 };
            letters.splice(at..at, odd.repeat(times));
        }
        5 => {
            let twice = letters.get(at..to).unwrap_or_default().to_vec();
            letters.splice(at..at, twice);
        }
        6 => {
            let from = dice.below(other.chars().count() + 1);
            let part = other.chars().skip(from).take(1 + dice.below(60));
            letters.splice(at..to, part.collect::<Vec<char>>());
        }
        _ => drop(letters.splice(at..to, odd)),
    }
}

/// What one test file holds: every text written in it, in order, and every file name.
pub struct Samples {
    pub file: String,
    pub names: Vec<String>,
    pub texts: Vec<Text>,
}

/// One text, the file it goes in, and the function it is written in. A test says a file's name and then what is in it,
/// so the name is the one written last before the text in the same function, or the first after it.
pub struct Text {
    pub text: String,
    pub name: Option<String>,
    pub function: Function,
}

/// A function of a test file, by its number in it. What one that is not a test writes, most tests start from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Function {
    pub number: usize,
    pub is_test: bool,
}

/// The samples of each test file of the named crates, in the same order each time.
/// `one` is the folder of any crate of the workspace: a test gives its own.
pub fn samples(one: &str, crates: &[&str]) -> Vec<Samples> {
    let all = Path::new(one).join("..");
    let mut sources = BTreeMap::new();
    for name in crates {
        for folder in ["src", "tests"] {
            sources_in(
                &all.join(name).join(folder),
                &format!("{name}/{folder}"),
                &mut sources,
            );
        }
    }
    (sources.into_iter())
        .filter_map(|(file, source)| of_source(file, &source))
        .collect()
}

/// The samples of one test file, if it has any.
pub fn of_source(file: String, source: &str) -> Option<Samples> {
    let all = written_in(source);
    let mut texts = Vec::new();
    for (at, (function, text)) in all.iter().enumerate() {
        if !is_a_name(text) && (6..20_000).contains(&text.len()) {
            let (before, after) = all.split_at(at);
            let near = |(own, name): &&(Function, String)| own == function && is_a_name(name);
            let name = (before.iter().rev().find(near)).or_else(|| after.iter().find(near));
            texts.push(Text {
                text: text.clone(),
                name: name.map(|(_, name)| name.clone()),
                function: *function,
            });
        }
    }
    let names: BTreeSet<&String> = (all.iter().map(|(_, text)| text))
        .filter(|text| is_a_name(text))
        .collect();
    let names = names.into_iter().cloned().collect();
    (!texts.is_empty()).then_some(Samples { file, names, texts })
}

/// The part of each Rust file under `folder` that is tests: all of a test file, and what follows `mod tests {`.
fn sources_in(folder: &Path, named: &str, into: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let named = format!("{named}/{name}");
        if entry.path().is_dir() {
            sources_in(&entry.path(), &named, into);
        } else if name.ends_with(".rs")
            && let Ok(source) = std::fs::read_to_string(entry.path())
        {
            if name.ends_with("tests.rs") || named.contains("/tests/") {
                into.insert(named, source);
            } else if let Some((_, tests)) = source.split_once("mod tests {") {
                into.insert(named, tests.to_owned());
            }
        }
    }
}

/// Every piece of text written between quotes in Rust source, as the program would hold it, with the function it is in.
pub fn written_in(source: &str) -> Vec<(Function, String)> {
    let mut found = Vec::new();
    let mut function = Function {
        number: 0,
        is_test: false,
    };
    // Where the code since the last function began, to see whether the next one is marked as a test.
    let mut since = 0;
    let mut rest = source;
    while let Some(at) = rest.find(['"', '/', '\'', 'r', 'f']) {
        let here = rest.get(at..).unwrap_or_default();
        // A comment, a letter in quotes, and a word that only begins with `r` or `f` are stepped over.
        if let Some(text) = here.strip_prefix("//") {
            rest = text.split_once('\n').map_or("", |(_, after)| after);
        } else if let Some(text) = here.strip_prefix('"') {
            let (text, after) = unescaped(text);
            found.push((function, text));
            rest = after;
        } else if let Some(text) = here.strip_prefix('\'') {
            let mut letters = text.chars();
            let escaped = letters.next() == Some('\\');
            rest = if escaped {
                let past = letters.as_str().char_indices().nth(1).map_or(0, |(i, _)| i);
                let after = letters.as_str().get(past..).unwrap_or_default();
                after.split_once('\'').map_or("", |(_, after)| after)
            } else {
                letters.as_str().strip_prefix('\'').unwrap_or(text)
            };
        } else if let Some((text, after)) = raw(here) {
            found.push((function, text.to_owned()));
            rest = after;
        } else {
            let at = source.len() - here.len();
            let before = source.get(since..at).unwrap_or_default();
            if here.starts_with("fn ") && before.ends_with([' ', '\n']) {
                function.number += 1;
                function.is_test = before.contains("#[test]");
                since = at;
            }
            rest = here.get(1..).unwrap_or_default();
        }
    }
    found
}

/// What a raw string (`r"..."`, `r#"..."#`) that `here` begins with holds, and what follows it.
fn raw(here: &str) -> Option<(&str, &str)> {
    let after = here.strip_prefix('r')?;
    let text = after.trim_start_matches('#');
    let hashes = after.len() - text.len();
    text.strip_prefix('"')?
        .split_once(&format!("\"{}", "#".repeat(hashes)))
}

/// The text up to the closing quote, with its escapes undone, and what follows the quote.
fn unescaped(from: &str) -> (String, &str) {
    let mut text = String::new();
    let mut letters = from.chars();
    while let Some(c) = letters.next() {
        match c {
            '"' => return (text, letters.as_str()),
            '\\' => match letters.next() {
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') => text.push('\r'),
                Some('0') => text.push('\0'),
                // A line carried on: what the next one is set in by goes.
                Some('\n') => letters = letters.as_str().trim_start().chars(),
                Some('x') => {
                    let code: String = letters.by_ref().take(2).collect();
                    text.extend(u8::from_str_radix(&code, 16).map(char::from));
                }
                Some('u') => {
                    let code: String = letters.by_ref().take_while(|c| *c != '}').collect();
                    let code = u32::from_str_radix(code.trim_start_matches('{'), 16);
                    text.extend(code.ok().and_then(char::from_u32));
                }
                other => text.extend(other),
            },
            c => text.push(c),
        }
    }
    (text, "")
}

/// Whether `text` reads as a file's name or its path inside an app.
fn is_a_name(text: &str) -> bool {
    let last = text.rsplit('/').next().unwrap_or(text);
    let ends_well = last.rsplit_once('.').is_some_and(|(_, end)| {
        (1..=14).contains(&end.len()) && end.starts_with(|c: char| c.is_ascii_alphabetic())
    });
    let bare = [
        "Dockerfile",
        "Containerfile",
        "Caddyfile",
        "Procfile",
        "Gemfile",
        "Pipfile",
        "Makefile",
    ];
    (ends_well || bare.contains(&last))
        && text.len() < 90
        && !text.starts_with(['/', '-'])
        && !text.contains("..")
        && !text.contains("//")
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
}

/// What is given to a reader: one text with no name, or an app's files.
type Given = Vec<(String, String)>;

/// How much of it a run of the tests does, so that each search ends in a few seconds: every sample so many times, or
/// one sample in so many, the same ones each time. `SV_DAMAGE_SECONDS` goes on past it, through every sample.
#[derive(Clone, Copy)]
pub enum Often {
    Times(usize),
    OneIn(usize),
}

/// Every text of every sample, damaged, given to `read` as it is. The test fails, and says what was read, where `read`
/// crashes or does not come to an end.
pub fn texts_hold(all: &[Samples], often: Often, read: impl Fn(&str) + Sync) {
    let given = |samples: &Samples, number: usize, dice: &mut Dice| {
        let text = samples.texts.get(number)?;
        let other = &samples.texts[dice.below(samples.texts.len())].text;
        Some(vec![(String::new(), damaged(dice, &text.text, other))])
    };
    hold(all, often, &given, &|given: &Given, _| {
        given.iter().for_each(|(_, text)| read(text));
    });
}

/// How many files a folder has beside the damaged one: more are seldom needed, and each takes time to write.
const BESIDE: usize = 5;

/// Apps as the tests make them, each in a folder given to `read`: the files one test writes, and those of the functions
/// beside it that are not tests, as they are, with the text whose turn it is damaged. `always` is in every folder, such
/// as a `stackvet.toml`.
pub fn folders_hold(
    all: &[Samples],
    often: Often,
    always: &[(&str, &str)],
    read: impl Fn(&Path) + Sync,
) {
    let given = |samples: &Samples, number: usize, dice: &mut Dice| {
        let turn = samples.texts.get(number)?;
        let other = &samples.texts[dice.below(samples.texts.len())].text;
        // Now and then under another name, and for a text whose function names no file, always.
        let any = samples.names.get(dice.below(samples.names.len()));
        let name = match dice.below(8) {
            0 => any,
            _ => turn.name.as_ref().or(any),
        };
        // For each file the test writes, one of the texts it puts there, and as much of what the functions beside it do.
        let mut beside: BTreeMap<&String, (bool, usize, &String)> = BTreeMap::new();
        for one in &samples.texts {
            let own = one.function == turn.function;
            if let Some(name) = &one.name
                && (own || !one.function.is_test)
            {
                let this = (own, dice.below(1000), &one.text);
                let held = beside.entry(name).or_insert(this);
                *held = (*held).max(this);
            }
        }
        let mut beside: Vec<_> = beside.into_iter().collect();
        beside.sort_by_key(|(_, (own, luck, _))| std::cmp::Reverse((*own, *luck)));
        let mut given: Given = (beside.into_iter().take(BESIDE))
            .map(|(name, (.., text))| (name.clone(), text.clone()))
            .collect();
        given.push((name?.clone(), damaged(dice, &turn.text, other)));
        Some(given)
    };
    hold(all, often, &given, &|given: &Given, place| {
        std::fs::remove_dir_all(place).ok();
        let always = always.iter().map(|(name, text)| (*name, *text));
        for (name, text) in (given.iter().map(|(n, t)| (n.as_str(), t.as_str()))).chain(always) {
            let to = place.join(name);
            // A name may be a folder's too, where another file is in it: the one that came first stands. Of two
            // texts for one file, the last does.
            if (to.parent()).is_some_and(|folder| std::fs::create_dir_all(folder).is_ok()) {
                std::fs::write(to, text).ok();
            }
        }
        read(place);
    });
}

fn locked<T>(one: &Mutex<T>) -> MutexGuard<'_, T> {
    one.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a search is on, and what the first crash in it said: one the program itself catches is here too, as is one
/// on a thread it started.
static SEARCHING: AtomicBool = AtomicBool::new(false);
static CRASHED: Mutex<Option<String>> = Mutex::new(None);
/// One search at a time in a process, since a crash does not say whose it is, and each uses the whole computer.
static ONE: Mutex<()> = Mutex::new(());

fn note_crashes() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |crash| {
            if SEARCHING.load(Ordering::SeqCst) {
                locked(&CRASHED).get_or_insert_with(|| crash.to_string());
            } else {
                before(crash);
            }
        }));
    });
}

fn number(name: &str) -> Option<usize> {
    std::env::var(name).ok()?.parse().ok()
}

type Make<'a> = &'a (dyn Fn(&Samples, usize, &mut Dice) -> Option<Given> + Sync);
type Read<'a> = &'a (dyn Fn(&Given, &Path) + Sync);

fn hold(all: &[Samples], often: Often, make: Make, read: Read) {
    let _one = locked(&ONE);
    let long = number("SV_DAMAGE_SECONDS").map(|s| Duration::from_secs(s as u64));
    let (times, one_in) = match often {
        _ if long.is_some() => (usize::MAX, 1),
        Often::Times(times) => (times, 1),
        Often::OneIn(one_in) => (1, one_in),
    };
    let work: Vec<(&Samples, usize)> = (all.iter())
        .flat_map(|s| (0..s.texts.len()).map(move |n| (s, n)))
        // The same text twice in a file has one turn.
        .filter(|(s, n)| (s.texts.iter().position(|t| t.text == s.texts[*n].text)) == Some(*n))
        .filter(|(s, n)| Dice::of(&s.texts[*n].text, usize::MAX).below(one_in) == 0)
        .collect();
    assert!(!work.is_empty(), "the setup: no samples were found");
    note_crashes();
    *locked(&CRASHED) = None;
    SEARCHING.store(true, Ordering::SeqCst);
    let found = search(&work, times, long, make, read);
    SEARCHING.store(false, Ordering::SeqCst);
    assert!(found.is_none(), "{}", found.unwrap_or_default());
}

/// Reads every sample, each worker the next one in turn, and says what the first crash was and what it was given.
fn search(
    work: &[(&Samples, usize)],
    times: usize,
    long: Option<Duration>,
    make: Make,
    read: Read,
) -> Option<String> {
    let (began, first) = (Instant::now(), number("SV_DAMAGE_ROUND").unwrap_or(0));
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let (next, over) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let busy: Vec<Mutex<Option<(Instant, String)>>> =
        (0..workers).map(|_| Mutex::new(None)).collect();
    // What each worker had in hand when a crash was seen: one of them did it.
    let in_hand = Mutex::new(Vec::new());
    let one = |mine: &Mutex<Option<(Instant, String)>>, folder: &Path| {
        let turn = next.fetch_add(1, Ordering::Relaxed);
        let (round, turn) = (turn / work.len(), turn % work.len());
        if round >= times || long.is_some_and(|long| began.elapsed() > long) {
            return false;
        }
        let round = first + round;
        let (samples, number) = work[turn];
        let mut dice = Dice::of(&samples.texts[number].text, round);
        let Some(given) = make(samples, number, &mut dice) else {
            return true;
        };
        let from = format!("{}, round {round}", samples.file);
        *locked(mine) = Some((Instant::now(), format!("{from}:{}", shown(&given))));
        let _ = catch_unwind(AssertUnwindSafe(|| read(&given, folder)));
        *locked(mine) = None;
        let crashed = locked(&CRASHED).is_some();
        if crashed {
            locked(&in_hand).push((from, given));
        }
        !crashed
    };
    let scratch = Scratch::new("sv-damage");
    std::thread::scope(|scope| {
        for (n, mine) in busy.iter().enumerate() {
            let (one, over, folder) = (&one, &over, scratch.join(n.to_string()));
            scope.spawn(move || {
                while one(mine, &folder) {}
                over.fetch_add(1, Ordering::SeqCst);
            });
        }
        while over.load(Ordering::SeqCst) < workers {
            std::thread::sleep(Duration::from_millis(20));
            for mine in &busy {
                if let Some((since, what)) = &*locked(mine)
                    && since.elapsed() > LONGEST
                {
                    never_ended(what);
                }
            }
        }
    });
    // For whoever runs the test: this module only ever runs in one.
    #[allow(clippy::print_stderr)]
    {
        eprintln!("{} read", next.load(Ordering::SeqCst) - workers);
    }
    let said = locked(&CRASHED).take()?;
    // Each again, alone; and then each of its files alone, so that what is said is as little as it takes.
    let crashes = |given: &Given| {
        let _ = catch_unwind(AssertUnwindSafe(|| read(given, &scratch.join("again"))));
        locked(&CRASHED).take()
    };
    for (from, given) in locked(&in_hand).iter() {
        if let Some(said) = crashes(given) {
            let least =
                (given.iter().map(|one| vec![one.clone()])).find(|one| crashes(one).is_some());
            let least = least.as_ref().unwrap_or(given);
            return Some(format!(
                "{said}\nwhen it read, from {from}:{}",
                shown(least)
            ));
        }
    }
    Some(format!(
        "{said}\nand not again when each was read alone: {}",
        locked(&in_hand).len()
    ))
}

/// Ends the whole test program: a thread cannot be stopped from outside. Written past the test harness, which would
/// keep what is printed and never show it.
fn never_ended(what: &str) -> ! {
    use std::io::Write as _;
    let said = format!("still reading after {} s: {what}\n", LONGEST.as_secs());
    std::io::stderr().write_all(said.as_bytes()).ok();
    std::process::exit(101)
}

fn shown(given: &Given) -> String {
    (given.iter())
        .map(|(name, text)| format!("\n  {name} {text:?}"))
        .collect()
}

#[cfg(test)]
#[path = "damage_tests.rs"]
mod tests;
