//! The questions only a person can answer, written for the AI coding tool to ask them.
//!
//! The owner is not a programmer, and three lists of questions sat in the report waiting for them:
//! the design questions, the security notes, and the checks to make by hand. The tool that wrote the
//! app is sitting in the same conversation and knows the code, so the owner asked (26 September
//! 2026) for the tool to be given the questions and to interview them: one question at a time, with
//! what the code says offered as a tip, and the answers recorded where `sv` reads them.
//!
//! Who answered is the part that has to stay honest. An answer the owner gave the tool in the chat is
//! written as theirs (`by = "owner"`), and counts as theirs, *attested by the owner*, only once they
//! record it with `sv review`, which lists every such answer and records them together (backlog
//! 0618). When the owner asks the tool to answer, it answers from the code and records
//! `by = "ai-tool"`, reported one tier lower as *stated by the AI coding tool*. A security notes
//! answer is always recorded as the tool's (`Written by: AI coding tool`, through
//! `stackvet_record_answer`), since `sv` cannot tell whose words it holds: in `sv review` the owner
//! makes it theirs (`mine`) or confirms it as the tool's reading. A section without the line counts as
//! the tool's.
//!
//! Nothing here credits anything. This writes instructions; what the answers are worth is decided
//! where they are read (`sv_check::design`, `sv_check::notes`).

use crate::{Report, Status};
use sv_check::human::{Item, Route};
use sv_frameworks::fence::Fence;
use sv_frameworks::told::{App, Piece, Shipped, Words, told};

/// How the tool is told to ask. Kept apart from the questions so a test can hold each rule to it.
pub const HOW_TO_ASK: &str = "\
How to ask them. These are for the person you are building this app with, not for you to answer:
- Ask one question at a time, in the words of its \"Ask\" line, and wait for the answer. Never paste
  the whole list.
- Before each question, look at the code you wrote and offer what you found as a tip. Quote the exact
  lines the tip rests on, with the file and line number, and say plainly that it is your reading of
  the code, not a check: \"config.py, line 12: `PERMANENT_SESSION_LIFETIME = 1800`. As I read it, a
  session ends after 30 minutes without use; nothing has tested that. Is that what you want?\" With
  no lines to quote, say so rather than describe code you have not shown. The \"where to look\" line
  under each question says where the answer is usually found, and \"In the code\", when a question
  has it, shows lines StackVet found by their names or their shape: start from those, and say when they do not do
  what their names suggest.
- Record the answer as the person gave it, as described in each part below. \"Not sure\" is a good
  answer, and is recorded as not-sure. A \"no\" is useful too: the report lists it as something to fix.
  Before there is code, a decision made now is recorded as planned, naming the file it will be in.
- Write by = \"owner\" only for an answer the person gave you themselves. It counts as theirs only
  once they run `sv review` in their own terminal, which shows them every answer given as theirs and
  records them together; never run it for them. If they ask you to answer, say what the code does,
  answer from that, and write by = \"ai-tool\". The report shows that as \"stated by the AI coding
  tool\", which is weaker than the person's own word, and says so.
- The person can confirm what you answered, and then it counts as much as their own word. Suggest
  something they can look at or try themselves (a page to open, a thing to try), not a yes-or-no,
  and write it beside your answer as a proposal: confirmed = { by = \"ai-tool\", how = \"what to
  look at, and what it should show\" }. It counts only once the person has done it and recorded it by
  running `sv review` in their own terminal. Never run `sv review` for them, and never write their
  name or a `seal` yourself: you cannot confirm your own answer.
- A finding you think is a false alarm: read the code first, and tell the person what you found. You
  may write it under `[[finding-review]]` with by = \"ai-tool\" as a proposal; it counts for nothing
  until the person has looked and recorded it by running `sv review` in their own terminal. Never
  run it for them or write their name or a `seal` yourself, and never change correct code only to
  make a warning go away.
- Never answer yes to make the report look better. An answer is a record of how the app is, and a
  wrong yes hides the one thing the question exists to find.
- They are in order of what is most at stake: level 1, the baseline every app needs, first. When the
  person has had enough, stop. What is unanswered stays on the list for next time.
- Afterward, check the app again (stackvet_check) so the answers are read.";

/// The questions for one app, as the person pastes them to their AI coding tool: marked as the server's answer is, since
/// they quote lines of the app's code.
pub fn text(report: &Report) -> String {
    told(|out| write(out, report)).to_string()
}

/// The same, into an answer, with the app's own text in it, its name and the lines of its code a question is about
/// (backlog 0487), fenced: the questions and how to ask them are `sv`'s own (deep review R9).
pub fn write(out: &mut Words, report: &Report) {
    let (lead, parts) = parts(report, out.fence());
    out.say(&[&lead]);
    for (_, part) in &parts {
        out.say(&[part]);
    }
}

/// The same in parts, so that an answer given a page at a time ends a page between two of them: what opens it, then
/// each group's heading and each question, a question's part with the question.
pub fn parts<'r, 'f>(
    report: &'r Report,
    fence: &'f Fence,
) -> (Words<'f>, Vec<(Option<&'r Item>, Words<'f>)>) {
    let design: Vec<&Item> = of(report, Route::AnswerInTheManifest);
    let notes: Vec<&Item> = of(report, Route::WriteItDown);
    let by_hand: Vec<&Item> = of(report, Route::GoAndLook);
    let total = design.len() + notes.len() + by_hand.len();

    let mut out = Words::of(
        fence,
        &[
            &"QUESTIONS FOR THE OWNER of ",
            &App(&report.app_name),
            &": ",
            &total,
            &" to ask.\n",
        ],
    );
    let mut parts = Vec::new();
    if total == 0 {
        out.say(&[
            &"\nThere is nothing to ask: every question that applies to this app has an answer from \
             the owner. That does not make the answers right, and the report still says how much \
             of the app nothing has checked.\n",
        ]);
        return (out, parts);
    }
    out.say(&[&"\n", &HOW_TO_ASK, &"\n"]);

    if !design.is_empty() {
        let heading: &[&dyn Piece] = &[
            &"\n1. HOW THE APP IS BUILT (",
            &design.len(),
            &"). Record each answer in stackvet.toml, in the `[design]` \
             section, keyed by its id:\n   \"V8.3.1\" = { answer = \"yes\", where = \"server/auth.py\", \
             by = \"owner\" }\n   `answer` is yes, no, not-sure, or planned (decided, not built yet); \
             `where` names the file that does it, or will, and is left out when there is none.\n",
        ];
        parts.push((None, Words::of(fence, heading)));
        for item in &design {
            let mut out = question(item, fence);
            if let Some(means) = &item.where_means {
                out.say(&[&"   `where` names ", &Shipped(means), &".\n"]);
            }
            if status_of(report, &item.id) == Some(Status::Stated) {
                out.say(&[
                    &"   Only you, the AI coding tool, have answered this so far. Tell the person \
                     what you answered and why, and record their answer if they give one. Or \
                     suggest how they can see it for themselves, as a proposal beside your \
                     answer: confirmed = { by = \"ai-tool\", how = \"what to look at, and what it \
                     should show\" }. If they look and agree, they record it by running `sv review` \
                     in their own terminal; never run it for them.\n",
                ]);
            }
            parts.push((Some(*item), out));
        }
    }

    if !notes.is_empty() {
        let heading: &[&dyn Piece] = &[
            &"\n",
            &if design.is_empty() { 1usize } else { 2 },
            &". WRITTEN DECISIONS (",
            &notes.len(),
            &"). These ask what the rules are, which only the person can \
             decide. Record each answer, in a sentence or two of the person's words (or from the \
             code, if they ask you to answer), with stackvet_record_answer and the question's id. \
             sv marks what it records `Written by: AI coding tool`, which the report counts for less, \
             as stated by the AI coding tool, and asks again: sv cannot tell the person's word from \
             yours, so nothing you record counts as theirs. Show them what you recorded, and tell \
             them to run `sv review` in their own terminal: it asks whether each answer is their own \
             decision (they type `mine`) or your reading they confirm. Never write or change that \
             line for them, or run `sv review` for them. Without the MCP server, write \
             the answer under the question in security-notes.md (`sv notes` makes the file) and \
             start it with `Written by: AI coding tool`; a section without that line counts as \
             yours. Either way, write only under a question with nothing under it, or over an \
             answer marked `Written by: AI coding tool`: any other answer may be the person's own \
             words, so ask them instead of changing it.\n",
        ];
        parts.push((None, Words::of(fence, heading)));
        for item in &notes {
            parts.push((Some(*item), question(item, fence)));
        }
    }

    if !by_hand.is_empty() {
        let heading: &[&dyn Piece] = &[
            &"\n",
            &(1 + usize::from(!design.is_empty()) + usize::from(!notes.is_empty())),
            &". CHECKS TO MAKE BY HAND (",
            &by_hand.len(),
            &"). Walk the person through each one, and help with the \
             part that is in the code. Then record what happened in stackvet.toml, in the \
             `[checked-by-hand]` section, keyed by its id:\n   \"V12.2.2\" = { result = \"done\", on = \
             \"2026-09-26\", by = \"owner\", how = \"Opened the live site; the padlock shows a \
             trusted certificate.\" }\n   `result` is done, problem, or not-yet; `on` is the day; \
             `how` is one sentence of what was done and seen, in the person's words, and is \
             required. A check you made yourself, reading the code, is by = \"ai-tool\"; to propose \
             that the person make it too, add confirmed = { by = \"ai-tool\", how = \"what to look \
             at\" } beside it, and they record it by running `sv review` in their own terminal. A problem is \
             worth recording: the report lists it as something to fix.\n",
        ];
        parts.push((None, Words::of(fence, heading)));
        for item in &by_hand {
            parts.push((Some(*item), question(item, fence)));
        }
    }
    (out, parts)
}

fn of(report: &Report, route: Route) -> Vec<&Item> {
    report
        .questions_for_you
        .iter()
        .filter(|i| i.route == route)
        .collect()
}

fn status_of(report: &Report, id: &str) -> Option<Status> {
    report
        .requirements
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.status)
}

fn question<'f>(item: &Item, fence: &'f Fence) -> Words<'f> {
    // The plain question is what to ask (backlog 0427). The standard's words stay in the structured
    // result's `how` and in the report, rather than doubling every question in a text that is paged.
    let mut out = Words::new(fence);
    out.say(&[
        &"\n - ",
        &Shipped(&item.id),
        &": ",
        &Shipped(&item.title),
        &"\n   Ask: ",
        &Shipped(&one_line(item.plain.as_deref().unwrap_or(&item.how))),
        &"\n",
    ]);
    if let Some(look) = &item.where_to_look {
        out.say(&[&"   Where to look: ", &Shipped(&one_line(look)), &"\n"]);
    }
    rests_on(&mut out, item);
    in_the_packages(&mut out, item);
    if let Some(why) = &item.why_not_checked {
        out.say(&[
            &"   Why StackVet cannot check it: ",
            &Shipped(&one_line(why)),
            &"\n",
        ]);
    }
    routes(&mut out, item);
    outbound(&mut out, item);
    pathways(&mut out, item);
    personal_fields(&mut out, item);
    crypto(&mut out, item);
    if let Some(token) = &item.token_audience {
        out.say(&[&"   ", &token.audience_said(), &"\n"]);
    }
    measured(&mut out, item);
    out
}

/// The checks that measure parts of a hand check's requirement, with this report's verdict on each (backlog 0610).
fn measured(out: &mut Words, item: &Item) {
    if item.measured_by.is_empty() {
        return;
    }
    out.say(&[&"   ", &sv_check::human::MEASURED_SAY, &"\n"]);
    for part in &item.measured_by {
        out.say(&[
            &"     ",
            &part.id,
            &", ",
            &part.what,
            &": ",
            &part.status,
            &"\n",
        ]);
    }
}

/// One thing found in the app's code: what it is, its file, and its line.
fn place(out: &mut Words, what: &dyn Piece, file: &str, line: usize) {
    out.say(&[&"     ", what, &" (", &App(file), &", line ", &line, &")"]);
}

fn and_more(out: &mut Words, more: usize) {
    if more > 0 {
        out.say(&[&"     And ", &more, &" more, not shown.\n"]);
    }
}

/// The draft cryptographic inventory (backlog 0494), with the sentence that says it is where to look and not evidence.
fn crypto(out: &mut Words, item: &Item) {
    let Some(found) = &item.crypto else {
        return;
    };
    out.say(&[&"   ", &sv_check::crypto_inventory::INVENTORY_SAYS, &"\n"]);
    for at in found.uses.iter().chain(&found.settings) {
        place(out, &at.what, &at.file, at.line);
        out.say(&[&"\n"]);
    }
    for file in &found.key_files {
        out.say(&[
            &"     a key or certificate file, ",
            &App(file),
            &" (not opened)\n",
        ]);
    }
    if !found.libraries.is_empty() {
        out.say(&[&"     cryptography libraries among the packages: "]);
        out.list(", ", found.libraries.iter().map(|l| App(l)));
        out.say(&[&"\n"]);
    }
    and_more(out, found.more);
}

/// The fields the app's schema shows that look like personal data (backlog 0497), with the sentence that says they are
/// where to look and not evidence.
fn personal_fields(out: &mut Words, item: &Item) {
    let Some(found) = &item.personal_fields else {
        return;
    };
    if !found.fields.is_empty() {
        out.say(&[&"   ", &sv_check::personal_fields::FIELDS_SAY, &"\n"]);
    }
    for field in &found.fields {
        place(out, &App(&field.name()), &field.file, field.line);
        out.say(&[&"\n"]);
    }
    and_more(out, found.more);
    if let Some(token) = &found.token {
        out.say(&[&"   ", &token.said(), &"\n"]);
    }
}

/// The ways into the app the code shows (backlog 0491), with the sentence that says they are where to look and not
/// evidence.
fn pathways(out: &mut Words, item: &Item) {
    let Some(found) = &item.pathways else {
        return;
    };
    out.say(&[&"   ", &sv_check::sign_in_paths::PATHWAYS_SAY, &"\n"]);
    for way in &found.ways {
        place(out, &way.what, &way.file, way.line);
        out.say(&[&"\n"]);
    }
    and_more(out, found.more);
}

/// The outbound rules the folder's infrastructure files set (backlog 0496), with the sentence that says they are where
/// to look and not evidence.
fn outbound(out: &mut Words, item: &Item) {
    let Some(found) = &item.outbound else {
        return;
    };
    out.say(&[&"   ", &sv_check::outbound_rules::RULES_SAY, &"\n"]);
    for r in &found.rules {
        place(out, &r.what, &r.file, r.line);
        out.say(&[
            &if r.open_to_all {
                ": it lets the app reach everywhere"
            } else {
                ""
            },
            &"\n",
        ]);
    }
    and_more(out, found.more);
}

/// The app's routes and what is written on each (backlog 0493), with the sentence that says they are where to look and
/// not evidence.
fn routes(out: &mut Words, item: &Item) {
    use sv_check::route_guards::{NONE_FOUND, ROUTES_SAY};
    let Some(table) = &item.routes else {
        return;
    };
    out.say(&[&"   ", &ROUTES_SAY, &"\n"]);
    for r in &table.routes {
        out.say(&[
            &"     ",
            // Flask takes any text as a method, so one that is not a method is the app's own words (backlog 0924).
            &r.method_said(),
            &" ",
            &App(&r.path),
            &" (",
            &App(&r.file),
            &", line ",
            &r.line,
            &"): ",
        ]);
        if r.guards.is_empty() {
            out.say(&[&NONE_FOUND]);
        } else {
            out.list(", ", r.guards.iter().map(|g| App(g)));
        }
        out.say(&[&"\n"]);
    }
    if table.more > 0 {
        out.say(&[
            &"     And ",
            &table.more,
            &if table.more == 1 {
                " more route, not shown.\n"
            } else {
                " more routes, not shown.\n"
            },
        ]);
    }
}

/// The packages of the app's a question is about (backlog 0490), with what the report says of them and the sentence
/// that they are where to look and not evidence.
fn in_the_packages(out: &mut Words, item: &Item) {
    let Some(found) = &item.in_the_packages else {
        return;
    };
    out.say(&[&"   In the packages, ", &Shipped(&found.finds), &": "]);
    let says = one_line(&found.says);
    // None of them (backlog 0609): `says` is the locator's own sentence for that, and nothing was found by its name.
    if found.packages.is_empty() {
        out.say(&[&"none. ", &Shipped(&says), &"\n"]);
        return;
    }
    out.list(", ", found.packages.iter().map(|p| App(p)));
    out.say(&[
        &". ",
        &Shipped(&says),
        &" ",
        &sv_check::human::PACKAGES_SAY,
        &"\n",
    ]);
}

/// The lines of the app's code a question is about (backlog 0487), and the sentence that says they are where to look
/// and not evidence.
fn rests_on(out: &mut Words, item: &Item) {
    let Some(rests_on) = &item.rests_on else {
        return;
    };
    out.say(&[&"   In the code, "]);
    out.joined(&rests_on.finds, "; ");
    out.say(&[&". ", &sv_check::human::POINTERS_SAY, &"\n"]);
    for place in &rests_on.places {
        out.say(&[&"     ", &App(&place.file), &", line ", &place.line, &":\n"]);
        for (n, text) in &place.lines {
            out.say(&[&"       ", n, &" | ", &App(text), &"\n"]);
        }
    }
    if rests_on.more > 0 {
        out.say(&[
            &"     And ",
            &rests_on.more,
            &if rests_on.more == 1 {
                " more place like these, not shown.\n"
            } else {
                " more places like these, not shown.\n"
            },
        ]);
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::HOW_TO_ASK;

    #[test]
    fn the_tool_is_told_whose_answer_is_whose() {
        // The rules that keep the tiers honest are only as good as the tool being told them.
        let flat = HOW_TO_ASK.split_whitespace().collect::<Vec<_>>().join(" ");
        for rule in [
            "one question at a time",
            "Quote the exact lines the tip rests on, with the file and line number",
            "your reading of the code, not a check",
            // Backlog 0618: the person's own answer, not one of the tool's they confirmed (that is `confirmed`).
            "Write by = \"owner\" only for an answer the person gave you themselves",
            "write by = \"ai-tool\"",
            "Never answer yes to make the report look better",
            "\"Not sure\" is a good answer",
        ] {
            assert!(
                flat.contains(rule),
                "the instructions lost {rule:?}:\n{HOW_TO_ASK}"
            );
        }
    }
}
