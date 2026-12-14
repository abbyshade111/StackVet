//! `tools/docs_page.py`, the owner's private set of pages holding `sv`'s documentation (ADR-058).
//!
//! The script is Python, as the other tools are; these tests run it, because a page that is wrong, or a
//! folder written over, would be found only by the owner otherwise.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use sv_frameworks::paths::Canonical;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonical()
        .unwrap()
}

fn script(args: &[&str]) -> Output {
    Command::new("python3")
        .arg("-I")
        .arg(repo().join("tools/docs_page.py"))
        .args(args)
        .output()
        .expect("python3 runs")
}

fn said(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn scratch(tag: &str) -> sv_frameworks::scratch::Scratch {
    let dir = sv_frameworks::scratch::Scratch::unmade(format!(
        "sv-docs-page-{tag}-{}",
        std::process::id()
    ));
    std::fs::remove_dir_all(&dir).ok();
    dir
}

#[test]
fn its_markdown_reader_passes_its_own_checks() {
    let out = script(&["--self-test"]);
    assert!(out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("checks passed"), "{}", said(&out));
}

#[test]
fn the_pages_hold_the_documents_and_leave_out_the_paper() {
    let dir = scratch("pages");
    let out = script(&["--out", dir.to_str().unwrap()]);
    let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap_or_default();
    let index = read("index.html");
    let adr = read("docs/adr/ADR-058.html");
    let guide = read("docs/GETTING-STARTED.html");
    let paper = dir.join("docs/paper").exists();
    let marked = dir.join(".stackvet-docs").is_file();
    std::fs::remove_dir_all(&dir).ok();

    assert!(out.status.success(), "{}", said(&out));
    assert!(marked, "the folder is marked as the tool's own");
    assert!(index.contains("StackVet's documentation"), "{index}");
    assert!(
        index.contains("href=\"docs/adr/ADR-058.html\""),
        "the index lists the records"
    );
    assert!(adr.contains("<h1"), "a record is a page of its own");
    assert!(
        guide.contains("On this page"),
        "a long document has its table of contents"
    );
    assert!(
        !paper,
        "the paper's drafts are left out, as the owner chose"
    );
    // Nor linked: the documents may name the folder, but no page points into it.
    assert!(!index.contains("href=\"docs/paper/"), "nor listed");
    // Fetches nothing: no script or style from anywhere, and the search index holds no `<` that
    // could end its own element.
    for page in [&index, &adr, &guide] {
        assert!(!page.contains("<script src"), "a script fetched");
        assert!(!page.contains("<link"), "a style fetched");
    }
    let data = index
        .split("id=\"index\">")
        .nth(1)
        .and_then(|rest| rest.split("</script>").next())
        .expect("the search index is in the page");
    assert!(data.len() > 1000, "the search index holds the documents");
    assert!(!data.contains('<'), "a `<` in the search index");
}

#[test]
fn it_writes_only_into_its_own_folder() {
    // A folder that is not the tool's own, with something in it, is left alone.
    let theirs = scratch("theirs");
    std::fs::create_dir_all(&theirs).unwrap();
    std::fs::write(theirs.join("notes.txt"), "the owner's").unwrap();
    let refused = script(&["--out", theirs.to_str().unwrap()]);
    let left = std::fs::read_dir(&theirs).unwrap().count();
    std::fs::remove_dir_all(&theirs).ok();
    assert!(!refused.status.success(), "{}", said(&refused));
    assert!(
        said(&refused).contains("was not made by this tool"),
        "{}",
        said(&refused)
    );
    assert_eq!(left, 1, "something was written into it");

    // Not inside the repository, where it could be committed.
    let inside = repo()
        .join("target")
        .join(format!("docs-page-test-{}", std::process::id()));
    let refused = script(&["--out", inside.to_str().unwrap()]);
    let made = inside.exists();
    std::fs::remove_dir_all(&inside).ok();
    assert!(!refused.status.success(), "{}", said(&refused));
    assert!(!made, "a folder was made inside the repository");

    // Its own folder is brought up to date: a page for a document that is gone goes, and only pages.
    let ours = scratch("ours");
    assert!(script(&["--out", ours.to_str().unwrap()]).status.success());
    std::fs::write(ours.join("docs/GONE.html"), "old").unwrap();
    std::fs::write(ours.join("docs/kept.txt"), "not a page").unwrap();
    let again = script(&["--out", ours.to_str().unwrap()]);
    let gone = !ours.join("docs/GONE.html").exists();
    let kept = ours.join("docs/kept.txt").exists();
    std::fs::remove_dir_all(&ours).ok();
    assert!(again.status.success(), "{}", said(&again));
    assert!(gone && kept);
}

#[test]
fn the_board_page_sorts_the_items_by_status_and_carries_the_tools_counts() {
    let dir = scratch("board");
    let out = script(&["--out", dir.to_str().unwrap()]);
    let board = std::fs::read_to_string(dir.join("backlog-board.html")).unwrap_or_default();
    let index = std::fs::read_to_string(dir.join("index.html")).unwrap_or_default();
    std::fs::remove_dir_all(&dir).ok();
    assert!(out.status.success(), "{}", said(&out));
    // The counts are the tool's own, so the page and `tools/backlog.py summary` cannot drift apart.
    let summary = Command::new("python3")
        .arg("-I")
        .arg(repo().join("tools/backlog.py"))
        .arg("summary")
        .output()
        .expect("python3 runs");
    let counts = String::from_utf8_lossy(&summary.stdout).trim().to_owned();
    assert!(counts.contains(" items: "), "the setup: {counts}");
    assert!(board.contains(&counts), "the board carries {counts:?}");
    assert!(
        index.contains(&counts) && index.contains("backlog-board.html"),
        "the index links the board"
    );
    // Every item once: a table row per item and a header row per table, so an item filed under two headings, or
    // under none, is caught by the count alone. A heading with no item has no table and says "None." (until 25
    // October 2026 this counted four header rows, and failed the day no item was claimed).
    let total: usize = counts
        .split(' ')
        .next()
        .unwrap()
        .parse()
        .expect("the summary starts with the count");
    let tables = board.matches("<table>").count();
    assert_eq!(
        tables + board.matches("<p>None.</p>").count(),
        4,
        "each of the four headings has a table or says None."
    );
    assert_eq!(
        board.matches("<tr>").count(),
        total + tables,
        "one row per item, plus a header row per table"
    );
    // Four headings in this order, and each item under the right one: the first open item the tool lists is
    // under "Still to come", the first claimed one (or, with none claimed, the first partly done one, which the page
    // lists there too) under "Being worked on", and the first held one under "On hold".
    let at = |needle: &str| {
        board
            .find(needle)
            .unwrap_or_else(|| panic!("{needle:?} is on the board"))
    };
    let (working, coming, holding, done) = (
        at("Being worked on"),
        at("Still to come"),
        at(">On hold <"),
        at(">Done <"),
    );
    assert!(
        working < coming && coming < holding && holding < done,
        "the headings are in order"
    );
    // The first item of a kind, or `None` when there is none, which the list says with its count line alone.
    let first_title = |flag: &str| -> Option<String> {
        let list = Command::new("python3")
            .arg("-I")
            .arg(repo().join("tools/backlog.py"))
            .args(["list", flag])
            .output()
            .expect("python3 runs");
        let line = String::from_utf8_lossy(&list.stdout)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned();
        if !line
            .split_whitespace()
            .next()
            .is_some_and(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        // The list prints the number, the kind, the parts, the sessions, then the title, cut at 80 characters.
        Some(
            line.split_whitespace()
                .skip(1)
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    // "Being worked on" holds what is claimed and what is partly done (`board` in tools/docs_page.py), so it says
    // None only when neither list has an item (backlog 0625 was the one partly done item, and nothing was claimed,
    // on 20 November 2026).
    for (flags, from, to) in [
        (&["--open"][..], coming, holding),
        (&["--claimed", "--partly"][..], working, coming),
        (&["--hold"][..], holding, done),
    ] {
        let section = &board[from..to];
        let Some((flag, title)) = flags
            .iter()
            .find_map(|flag| first_title(flag).map(|title| (*flag, title)))
        else {
            let flags = flags.join(" or ");
            assert!(
                section.contains("<p>None.</p>"),
                "no {flags} item, and its heading says None."
            );
            continue;
        };
        let word = title
            .rsplit(' ')
            .find(|w| w.len() > 5)
            .unwrap_or(&title)
            .to_owned();
        // The page writes each title through Python's `html.escape`, so a quote or an apostrophe in the title is
        // `&quot;` or `&#x27;` there, and is looked for so (until 21 November 2026 it was looked for as typed, and the
        // first open item with `"` in its title, backlog 0697, or `'` in its cut-off word, failed the test).
        assert!(
            section.contains(&html_escaped(&word))
                || section.contains(&html_escaped(&title.replace('`', ""))),
            "the first {flag} item ({title:?}) is under its heading"
        );
    }
}

/// Text as Python's `html.escape(text)` writes it, which is how `tools/docs_page.py` writes each title on the board.
fn html_escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
