//! An answer in parts: `stackvet_plan`, `stackvet_check` and `stackvet_spec`, in pieces an AI coding tool takes in whole.
//!
//! Found in the loop pilot (5 October 2026, BACKLOG "`sv`'s plan is too big for an AI tool to take in as one
//! answer"): the plan for the trials' club app was 115,618 characters, and Claude Code refused to pass it to the
//! model, saving it to a file instead; a check of one build, 50.2 KB, was saved to a file the same way. The builder
//! then read both back in pieces with a script it wrote. What a builder is given should be what it reads.
//!
//! # The budget, and where it comes from
//!
//! Claude Code is the tool the pilot used, and its limits are the ones on record:
//!
//! - **It refuses an MCP result over 25,000 tokens** (`MAX_MCP_OUTPUT_TOKENS`, its documented default), saving it
//!   to a file and telling the model only where. The plan hit this one.
//! - **It saves any tool result over 50,000 characters to a file** and shows the model a 2 KB preview. The check hit
//!   this one, at 50.2 KB; a check of 38 KB in the same trials was passed whole. The 50,000 is not in Claude Code's
//!   documentation: it was read from the program the pilot ran (2.1.286), where it is the default for every MCP tool,
//!   and it agrees with what the transcripts show.
//! - **It hands the model the structured result, not the text**, when a tool sends one: the pilot's saved files
//!   are the structured result as compact JSON. So the structured result has to fit as well as the text does;
//!   other clients read the text.
//!
//! [`ANSWER_BUDGET`] keeps each answer, its text and its structured result each measured on its own, to 40,000
//! bytes: a fifth under the 50,000 characters (a byte is never fewer characters than one), and about 10,000 to
//! 13,000 tokens, half Claude Code's token limit. Other clients' limits were not found on record; one that passes
//! less than this would still need the parts, which is why they are small rather than just under Claude Code's line.
//!
//! # What an answer holds
//!
//! An answer is made of sections, in the order of the whole answer, each in pages of at most [`PAGE`]. Asked
//! with no `section`, the tool gives the whole answer exactly as before when it fits the budget, so a small app sees
//! no change. When it does not, it gives as many pages as fit, in the order a builder needs them (for a plan: the
//! decisions and the run settings before the requirements), and then a list of every section with its pages and the
//! argument that asks for each. `section` and `page` ask for a page, and the answer holds the pages after it in
//! that section while they fit; `"section": "all"` gives the whole answer at once, as before, for a client that
//! takes it.
//!
//! **Nothing is dropped.** Every page is cut from the same sections the whole answer is joined from, at the end of a
//! line, and the structured result is cut at the same places: the items on a page are the items of its lines. A
//! field a page holds none of is left out of that page's structured result, never sent empty, so an absent list
//! cannot be read as "none"; `part` in it says which pages it holds. A test joins every page of the club app's plan
//! and check and holds them to the whole answer.
//!
//! **The app's text stays fenced in every part** (deep review R9): each answer is made with `told::told`, so its
//! tags are named for that answer and appear nowhere in it, and it says first what they mean.

use anyhow::{Result, bail};
use serde_json::{Map, Value, json};
use sv_frameworks::said;
use sv_report::fence::Fence;
use sv_report::told::{Said, Told, Words, told};

/// The most one answer holds, in bytes: its text, and separately its structured result as compact JSON. See the
/// module's documentation for why 40,000.
pub const ANSWER_BUDGET: usize = 40_000;

/// What is kept back from [`ANSWER_BUDGET`] in a whole answer's structured result for the list of where the app's
/// own text is in it, which the server adds once the answer is made (`appText`, 25 December 2026). A test holds
/// every answer's list to it.
pub const APP_TEXT_ROOM: usize = 1_000;

/// Whether an answer given whole fits one answer: its text, and its structured result with room for `appText`.
pub fn fits_whole(text: &Told, structured: &Value) -> bool {
    text.text().len() <= ANSWER_BUDGET
        && structured.to_string().len() + APP_TEXT_ROOM <= ANSWER_BUDGET
}

/// The most the pages in one answer hold together, leaving the rest of [`ANSWER_BUDGET`] for what frames them: the
/// list of sections, the line naming each page, what the fence's tags mean, and the fields every part carries.
pub const PAGE_BUDGET: usize = 30_000;

/// The most one page holds, in its text and in its structured items alike: half of [`PAGE_BUDGET`], so that a
/// first answer can hold the start of a long section after the short ones before it, and an answer asked for one
/// page can hold the next too. An item larger than this has a page of its own.
pub const PAGE: usize = 15_000;

/// One line or a few of an answer, and the item of the structured result it shows, if any.
pub struct Item<'f> {
    pub text: Words<'f>,
    /// The structured result's list this item belongs in, and the item.
    pub data: Option<(&'static str, Value)>,
}

impl<'f> Item<'f> {
    pub fn text(text: Words<'f>) -> Item<'f> {
        Item { text, data: None }
    }
    pub fn with(text: Words<'f>, field: &'static str, data: Value) -> Item<'f> {
        Item {
            text,
            data: Some((field, data)),
        }
    }
}

/// One section of an answer.
pub struct Section<'f> {
    /// The name `section` asks for it by.
    pub name: &'static str,
    /// What it is, in `sv`'s own words: the list of sections and the structured result both name it.
    pub title: Said,
    /// What opens it, on its first page.
    pub lead: Words<'f>,
    pub items: Vec<Item<'f>>,
    /// The structured result's lists its items fill.
    pub fields: &'static [&'static str],
}

impl<'f> Section<'f> {
    /// A section of the answer `fence` is for.
    pub fn new(
        fence: &'f Fence,
        name: &'static str,
        title: Said,
        fields: &'static [&'static str],
    ) -> Section<'f> {
        Section {
            name,
            title,
            lead: Words::new(fence),
            items: Vec::new(),
            fields,
        }
    }

    /// Adds its whole text, as the whole answer has it.
    pub fn write(&self, out: &mut Words) {
        out.say(&[&self.lead]);
        for item in &self.items {
            out.say(&[&item.text]);
        }
    }

    /// The items on each page. The first page also holds the lead; a section with no items has one page.
    fn pages(&self) -> Vec<std::ops::Range<usize>> {
        let mut pages = Vec::new();
        let (mut start, mut text, mut data) = (0, self.lead.text().len(), 0);
        for (n, item) in self.items.iter().enumerate() {
            let (t, d) = (item.text.text().len(), item_bytes(item));
            if n > start && (text + t > PAGE || data + d > PAGE) {
                pages.push(start..n);
                (start, text, data) = (n, 0, 0);
            }
            text += t;
            data += d;
        }
        pages.push(start..self.items.len());
        pages
    }
}

/// Pages in the order given, while they fit [`PAGE_BUDGET`] together; always the first.
fn fill(
    order: impl Iterator<Item = (usize, usize)>,
    sections: &[Section],
    pages: &[Vec<std::ops::Range<usize>>],
) -> Vec<(usize, usize)> {
    let (mut units, mut text, mut data) = (Vec::new(), 0, 0);
    for (s, p) in order {
        let section = &sections[s];
        let items = &section.items[pages[s][p].clone()];
        let lead = if p == 0 { section.lead.text().len() } else { 0 };
        let t = lead + items.iter().map(|i| i.text.text().len()).sum::<usize>();
        let d: usize = items.iter().map(item_bytes).sum();
        if !units.is_empty() && (text + t > PAGE_BUDGET || data + d > PAGE_BUDGET) {
            break;
        }
        units.push((s, p));
        (text, data) = (text + t, data + d);
    }
    units
}

/// What an item adds to the structured result, as compact JSON with the comma between it and the next.
fn item_bytes(item: &Item) -> usize {
    item.data
        .as_ref()
        .map_or(0, |(_, v)| v.to_string().len() + 1)
}

/// What the tool was asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// No `section`: the whole answer if it fits, and otherwise its first pages and the list of the rest.
    First,
    /// `"section": "all"`: the whole answer, whatever its size.
    All,
    /// One page of one section.
    Part { section: String, page: usize },
}

/// Reads `section` and `page` from a tool's arguments, refusing a section the tool does not have.
pub fn ask(args: &Value, tool: &str, names: &[&str]) -> Result<Ask> {
    let section = args.get("section").filter(|v| !v.is_null());
    let page = args.get("page").filter(|v| !v.is_null());
    let page = match page {
        None => None,
        Some(p) => match p.as_u64() {
            Some(p) if p >= 1 => Some(p as usize),
            _ => bail!("`page` for {tool} is a whole number from 1"),
        },
    };
    let Some(section) = section else {
        if page.is_some() {
            bail!(
                "`page` for {tool} needs a `section` too; the sections are {}",
                names.join(", ")
            );
        }
        return Ok(Ask::First);
    };
    let Some(section) = section.as_str() else {
        bail!(
            "`section` for {tool} is one of {}, or all",
            names.join(", ")
        );
    };
    if section == "all" {
        return Ok(Ask::All);
    }
    if !names.contains(&section) {
        bail!(
            "{tool} has no section {section:?}; its sections are {}, or all for the whole answer",
            names.join(", ")
        );
    }
    Ok(Ask::Part {
        section: section.to_owned(),
        page: page.unwrap_or(1),
    })
}

/// One answer of a tool whose answer comes in parts.
pub struct Answer<'a> {
    pub tool: &'static str,
    /// What the answer is, for the list of parts: "plan", "check" or "spec".
    pub what: &'static str,
    /// Its sections, in the order of the whole answer, made with the fence given.
    pub sections: &'a dyn for<'f> Fn(&'f Fence) -> Vec<Section<'f>>,
    /// The sections the first answer starts with, in that order; the rest follow in the whole answer's order.
    pub first: &'a [&'static str],
    /// Sections the first answer never holds, only names in its list of parts with how to ask for them.
    pub only_asked: &'a [&'static str],
    /// The structured result's fields every part carries.
    pub always: Map<String, Value>,
    /// The whole answer, as it was before it came in parts.
    pub whole_text: &'a dyn Fn(&mut Words),
    pub whole_structured: Value,
}

/// The tool's result for what was asked.
pub fn respond(answer: &Answer, ask: &Ask) -> Result<Value> {
    let whole = || told(|out| (answer.whole_text)(out));
    let whole_result = |text: &Told| result(text, answer.whole_structured.clone());
    // The pages are worked out with a fence whose tags are as long as any answer's, so they come out the same
    // size in every answer: a tag's name is always the same length.
    let fence = Fence::for_draft("");
    let measured = (answer.sections)(&fence);
    let pages: Vec<Vec<std::ops::Range<usize>>> = measured.iter().map(Section::pages).collect();
    let index = |name: &str| measured.iter().position(|s| s.name == name);
    let units: Vec<(usize, usize)> = match ask {
        Ask::All => return Ok(whole_result(&whole())),
        Ask::First => {
            let text = whole();
            if fits_whole(&text, &answer.whole_structured) {
                return Ok(whole_result(&text));
            }
            let mut order: Vec<usize> = answer.first.iter().filter_map(|n| index(n)).collect();
            let rest: Vec<usize> = (0..measured.len())
                .filter(|n| !order.contains(n) && !answer.only_asked.contains(&measured[*n].name))
                .collect();
            order.extend(rest);
            let all = order
                .iter()
                .flat_map(|&s| (0..pages[s].len()).map(move |p| (s, p)));
            fill(all, &measured, &pages)
        }
        Ask::Part { section, page } => {
            let s = index(section).expect("the section was checked against the tool's names");
            if *page > pages[s].len() {
                bail!(
                    "{}'s section {section} has {} page{}, so there is no page {page}",
                    answer.tool,
                    pages[s].len(),
                    if pages[s].len() == 1 { "" } else { "s" }
                );
            }
            // The page asked for, and the ones after it in the same section while they fit.
            fill(
                (page - 1..pages[s].len()).map(|p| (s, p)),
                &measured,
                &pages,
            )
        }
    };

    let text = told(|out| {
        let sections = (answer.sections)(out.fence());
        for &(s, p) in &units {
            let section = &sections[s];
            let mut body = Words::new(out.fence());
            if p == 0 {
                body.say(&[&section.lead]);
            }
            for item in &section.items[pages[s][p].clone()] {
                body.say(&[&item.text]);
            }
            // A page with no text (an empty section, or one in the structured result only) is named in
            // the list of parts, not given a line of its own here.
            if !body.text().is_empty() {
                out.say(&[
                    &MARK,
                    &section.name,
                    &", page ",
                    &(p + 1),
                    &" of ",
                    &pages[s].len(),
                    &"]\n",
                    &body,
                ]);
            }
        }
        list_of_parts(out, answer, &sections, &pages, &units);
    });

    let mut structured = answer.always.clone();
    for &(s, p) in &units {
        let section = &measured[s];
        for field in section.fields {
            let items: Vec<Value> = section.items[pages[s][p].clone()]
                .iter()
                .filter_map(|i| i.data.as_ref())
                .filter(|(f, _)| f == field)
                .map(|(_, v)| v.clone())
                .collect();
            let none_at_all = !section
                .items
                .iter()
                .any(|i| i.data.as_ref().is_some_and(|(f, _)| f == field));
            // A list is sent when this part holds some of it, or when it is empty and this is where it would be.
            if !items.is_empty() || (none_at_all && p == 0) {
                let list = structured
                    .entry(field.to_string())
                    .or_insert_with(|| json!([]));
                list.as_array_mut()
                    .expect("a field filled by items is a list")
                    .extend(items);
            }
        }
    }
    structured.insert(
        "part".to_owned(),
        json!({
            "shown": units.iter().map(|&(s, p)| json!({
                "section": measured[s].name, "page": p + 1, "pages": pages[s].len(),
            })).collect::<Vec<_>>(),
            "sections": measured.iter().zip(&pages).map(|(s, p)| json!({
                "section": s.name, "title": &*s.title, "pages": p.len(),
                "fields": s.fields,
            })).collect::<Vec<_>>(),
            "howToAsk": &*how_to_ask(answer),
        }),
    );
    Ok(result(&text, Value::Object(structured)))
}

/// A tool's result: what it says, and the same as data. Every result of every tool is written here or in
/// `mcp::protocol::tool_error`, and both take a `Told`, so no text reaches an AI coding tool that is not `sv`'s own or
/// fenced (backlog 0924; ADR-197).
pub fn result(text: &Told, structured: Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": text.text() }],
        "structuredContent": structured,
        "isError": false,
    })
}

/// What opens each page in an answer's text, before the section's name and the page.
pub const MARK: &str = "[part: ";

/// What opens the list of parts at the end of an answer's text.
pub const PARTS: &str = "[the parts of this answer]";

fn how_to_ask(answer: &Answer) -> Said {
    said![
        "Call ",
        answer.tool,
        " again",
        // The spec is the same for every app; a plan and a check are of one.
        if answer.what == "spec" {
            ""
        } else {
            " for the same app"
        },
        " with `section` set to a section's name, and `page` when it has more \
         than one page (pages start at 1). `\"section\": \"all\"` gives the whole ",
        answer.what,
        " at once, which may be more than you can take in whole.",
    ]
}

fn list_of_parts(
    out: &mut Words,
    answer: &Answer,
    sections: &[Section],
    pages: &[Vec<std::ops::Range<usize>>],
    units: &[(usize, usize)],
) {
    const { assert!(ANSWER_BUDGET == 40_000, "the words below say 40,000") };
    out.say(&[
        &"\n",
        &PARTS,
        &"\nThis ",
        &answer.what,
        &" is in parts so that each answer fits what an AI coding tool takes in whole, about \
         40,000 characters. Nothing is left out: every part below is a piece of the whole ",
        &answer.what,
        &". ",
        &how_to_ask(answer),
        &"\n",
    ]);
    for (s, section) in sections.iter().enumerate() {
        let n = pages[s].len();
        let shown: Vec<usize> = units
            .iter()
            .filter(|(u, _)| *u == s)
            .map(|(_, p)| p + 1)
            .collect();
        let no_text = section.lead.text().is_empty()
            && section.items.iter().all(|i| i.text.text().is_empty());
        out.say(&[&"- `", &section.name, &"`: ", &section.title]);
        if section.items.is_empty() && no_text {
            out.say(&[&", empty"]);
        } else if no_text {
            out.say(&[&", in the structured result only"]);
        }
        out.say(&[&", ", &n, &if n == 1 { " page" } else { " pages" }]);
        if shown.len() == n {
            out.say(&[&", shown here"]);
        } else if let (Some(&first), Some(&last)) = (shown.first(), shown.last()) {
            if first == last {
                out.say(&[&", page ", &first, &" shown here"]);
            } else {
                out.say(&[&", pages ", &first, &" to ", &last, &" shown here"]);
            }
            if first > 1 {
                out.say(&[
                    &"; earlier pages with {\"section\": \"",
                    &section.name,
                    &"\", \"page\": 1}",
                ]);
            }
            if last < n {
                out.say(&[
                    &"; ask for the next with {\"section\": \"",
                    &section.name,
                    &"\", \"page\": ",
                    &(last + 1),
                    &"}",
                ]);
            }
        } else if n == 1 {
            out.say(&[&": {\"section\": \"", &section.name, &"\"}"]);
        } else {
            out.say(&[
                &": {\"section\": \"",
                &section.name,
                &"\", \"page\": 1} to ",
                &n,
            ]);
        }
        out.say(&[&"\n"]);
    }
}

#[cfg(test)]
mod fits_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A section `name` with `n` items of `size` bytes of text each, every one an item of `field`.
    fn items<'f>(fence: &'f Fence, field: &'static str, n: usize, size: usize) -> Vec<Item<'f>> {
        (0..n)
            .map(|i| {
                let blank: &'static str = " ".repeat(size - 2).leak();
                let text = Words::of(fence, &[&blank, &(i % 10), &"\n"]);
                assert_eq!(text.text().len(), size, "the setup");
                Item::with(text, field, json!(i))
            })
            .collect()
    }

    fn sections(fence: &Fence) -> Vec<Section<'_>> {
        // Two lists in one section, the first filling more than a page, then a list nobody has items of.
        let mut both = Section::new(fence, "both", "Two lists".into(), &["first", "second"]);
        both.lead.say(&[&"## Both\n"]);
        both.items = items(fence, "first", 14, 2_000);
        both.items.extend(items(fence, "second", 3, 2_000));
        let mut empty = Section::new(fence, "empty", "Nothing".into(), &["none"]);
        empty.lead.say(&[&"## Empty\n"]);
        vec![both, empty]
    }

    fn whole_text(out: &mut Words) {
        sections(out.fence()).iter().for_each(|s| s.write(out));
    }

    fn answer() -> Answer<'static> {
        let mut always = Map::new();
        always.insert("app".to_owned(), json!("t"));
        Answer {
            tool: "t",
            what: "test",
            sections: &sections,
            first: &["both", "empty"],
            only_asked: &[],
            always,
            whole_text: &whole_text,
            whole_structured: json!({ "app": "t", "first": [], "second": [], "none": [], "padding": "x".repeat(ANSWER_BUDGET) }),
        }
    }

    fn part(section: &str, page: usize) -> Value {
        respond(
            &answer(),
            &Ask::Part {
                section: section.to_owned(),
                page,
            },
        )
        .unwrap()["structuredContent"]
            .clone()
    }

    #[test]
    fn a_list_a_page_holds_none_of_is_left_out_and_an_empty_one_is_sent_empty() {
        // The setup: the section is on three pages, the first list on the first two and the second list only on
        // the last, and the first two pages fit one answer together.
        let pages = sections(&Fence::none())[0].pages();
        assert_eq!(pages, [0..7, 7..14, 14..17]);
        let first = part("both", 1);
        assert_eq!(
            first["part"]["shown"].as_array().unwrap().len(),
            2,
            "{first:#}"
        );
        assert_eq!(first["first"].as_array().unwrap().len(), 14, "{first:#}");
        assert!(first.get("second").is_none(), "{first:#}");
        let last = part("both", 3);
        assert!(last.get("first").is_none(), "{last:#}");
        assert_eq!(last["second"], json!([0, 1, 2]));
        // A list with no items at all is sent empty where it would be, so "none" is said.
        assert_eq!(part("empty", 1)["none"], json!([]));
        assert_eq!(part("empty", 1)["app"], "t");
    }

    #[test]
    fn a_section_only_asked_for_is_named_in_the_first_answer_and_not_shown() {
        // Backlog 0337: the person's questions do not change between edits, so a check's first answer
        // counts them and says how to ask, and holds none of them even with room to spare.
        let answer = Answer {
            first: &["empty"],
            only_asked: &["both"],
            ..answer()
        };
        let first = respond(&answer, &Ask::First).unwrap();
        let shown = &first["structuredContent"]["part"]["shown"];
        assert_eq!(
            shown,
            &json!([{ "section": "empty", "page": 1, "pages": 1 }]),
            "{first:#}"
        );
        assert!(first["structuredContent"].get("first").is_none());
        let said = first["content"][0]["text"].as_str().unwrap();
        assert!(
            said.contains(
                "- `both`: Two lists, 3 pages: {\"section\": \"both\", \"page\": 1} to 3"
            ),
            "{said}"
        );
        // Asked for, it comes.
        let asked = respond(
            &answer,
            &Ask::Part {
                section: "both".to_owned(),
                page: 1,
            },
        )
        .unwrap();
        assert_eq!(
            asked["structuredContent"]["first"]
                .as_array()
                .unwrap()
                .len(),
            14
        );
    }

    #[test]
    fn an_item_larger_than_a_page_has_a_page_of_its_own() {
        let fence = Fence::none();
        let mut s = Section::new(&fence, "big", said![], &["x"]);
        s.items = items(&fence, "x", 1, 10);
        s.items.extend(items(&fence, "x", 1, PAGE + 1));
        s.items.extend(items(&fence, "x", 1, 10));
        assert_eq!(s.pages(), [0..1, 1..2, 2..3]);
    }

    #[test]
    fn what_is_asked_for_is_read_and_a_section_that_is_not_there_refused() {
        let names = &["a", "b"];
        assert_eq!(ask(&json!({}), "t", names).unwrap(), Ask::First);
        assert_eq!(
            ask(&json!({ "section": "all" }), "t", names).unwrap(),
            Ask::All
        );
        assert_eq!(
            ask(&json!({ "section": "b", "page": 3 }), "t", names).unwrap(),
            Ask::Part {
                section: "b".to_owned(),
                page: 3
            }
        );
        assert_eq!(
            ask(&json!({ "section": "a" }), "t", names).unwrap(),
            Ask::Part {
                section: "a".to_owned(),
                page: 1
            }
        );
        for bad in [
            json!({ "section": "c" }),
            json!({ "page": 2 }),
            json!({ "section": "a", "page": 0 }),
            json!({ "section": "a", "page": "2" }),
            json!({ "section": 1 }),
        ] {
            assert!(ask(&bad, "t", names).is_err(), "{bad}");
        }
    }
}
