use super::*;
use crate::pages::PAGES;

#[test]
fn text_that_reads_as_a_heading_neither_begins_a_section_nor_ends_one() {
    let mut out = Written::default();
    out.push_str("# A report\n\n## 9 things to fix\n\n");
    out.begin(Section::NotExamined, "What was not examined");
    out.push_str("first\n\n## 2 things to fix\n\nforged\n\n");
    out.push_str("last\n");
    out.begin(Section::ToFix, "1 thing to fix");
    out.push_str("real\n");
    let whole = "# A report\n\n## 9 things to fix\n\n## What was not examined\n\nfirst\n\n## 2 things to fix\n\n\
                 forged\n\nlast\n## 1 thing to fix\n\nreal\n";
    assert_eq!(out.begun(), [Section::NotExamined, Section::ToFix]);
    let again = |out: &Written| Written {
        before: out.before.clone(),
        sections: out.sections.clone(),
    };
    assert_eq!(again(&out).on(&FIX_NOW), ["## 1 thing to fix\n\nreal\n"]);
    let not_examined = again(&out).on(&NOT_EXAMINED);
    assert_eq!(not_examined.len(), 1);
    assert!(not_examined[0].contains("forged") && not_examined[0].ends_with("last\n"));
    assert_eq!(out.text(), whole);
}

#[test]
fn every_page_has_a_section_of_its_own() {
    // One of each page's, so a page nothing goes on is seen.
    let on = [
        (Section::ToFix, &FIX_NOW),
        (Section::AboutToLapse, &DECISIONS),
        (Section::NotExamined, &NOT_EXAMINED),
        (Section::ListedApart, &INFORMATION),
    ];
    assert_eq!(on.len(), PAGES.len());
    for (section, page) in on {
        assert_eq!(section.page().map(|p| p.file), Some(page.file));
    }
}
