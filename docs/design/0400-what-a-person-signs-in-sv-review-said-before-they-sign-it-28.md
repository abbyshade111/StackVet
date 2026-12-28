# What a person signs in sv review, said before they sign it (28 December 2026)

The owner, on their own pipeline: "issues with sv review have come up where I am attesting to things without really
understanding the full meaning". Typing `owner` at every question of a throwaway app signed 17 checks by hand that
nobody had made, 14 of them from checklist lines that ask a question (backlog 0991). A seal shows who signed and cannot
show that they knew what they signed, so what they are shown first is part of the evidence. ADR-174 is the decision;
this is how it is built.

- **A tick is a note.** `review/ticks.rs` offers the checklist lines `report.json` marks `tick: true` and writes each as
  a sealed `[[checklist-done]]`. `sv_report::checklist::Line::tick` decides which, where the line is made, so nothing
  guesses from its words. Questions and lines about findings are counted, with where they are settled.
- **A check by hand has its own prompt,** `review/by_hand.rs`: the requirement, how to make the check, and then the
  person's own words. `sv_check::hand::from_a_tick` is how an entry from an old tick is known: its first words, which
  only `sv` wrote and which are under the seal.
- **Four lines before every question,** in one file, `review/meaning.rs`, so they can be read and changed together. Each
  is checked against what the report does: an accepted risk says it still fails a build, since it stays in `findings`.
  For a finding, the last report's title, impact, and requirements are shown too: the entry has only a rule and a file.
- **Words are put right before they are signed,** `review/editor.rs`. What the keys do and what is drawn are plain
  functions of bytes and text, tested against a small screen; only reading the keys needs a terminal. The line is broken
  into rows here rather than by the terminal, since terminals differ on where the cursor is after a full row. Its
  escape sequences go straight to the terminal, past the filter that writes any other out as text.

How it is held: a test of its own for each kind of question, that the four lines come before it and that not knowing
records nothing (`meaning_tests.rs`); one word at every question signing no check by hand, and an old tick crediting
nothing in a real report (`ticks_tests.rs`); and a typo put right with the arrow keys at a real terminal
(`tests/review_edit_terminal.rs`).
