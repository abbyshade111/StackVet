# Nothing removes one entry at a time from the rule data to see whether a test notices

**Status:** done, 31 December 2026

**Asked for,** by the owner on 28 December 2026, as one of six ideas to file for a later session; the session that filed
them was asked not to build them.
Each is a new kind of check on the products, so it needs a decision record of its own when it is built (a dated
"Later" entry on `docs/adr/ADR-170.md`, or a new record where it is not the weekly run).

**Order,** by the owner's word of 28 December 2026: it waits on no other item.

**What happens.** `cargo mutants` changes Rust only. Much of what `sv` and `cv` decide is in data: a rule in
`data/ast-rules.json`, a default in `data/config-defaults.json`, and the other files `data/README.md` lists. A rule
removed or a default flipped there is invisible to the weekly run (ADR-170), and nothing else tries it.

**What to do.** A small script under `tools/` (its purpose at its top) that removes or flips one entry at a time in
a data file, runs the tests that read it, puts the entry back, and lists the entries no test noticed. Start with
`data/ast-rules.json` and `data/config-defaults.json`. Time one entry first: if each costs a full `cargo test` of a
large crate, choose the tests to run as ADR-170's trial chose its scope, and say what was chosen. The script works on
a copy, never on the checked-in file, so a run that is stopped halfway leaves `data/` as it was. Whether it becomes a
weekly job is a decision for when its first list has been read.

**Built,** 30 December 2026: `tools/rule_data_breaks.py` and ADR-191, which holds the first list's numbers. What it found is backlog 1073. One entry costs 9 to
14 seconds and no build. The tests asked are `sv-check`'s that load the rules, and all of `cv-rules`; `sv-cli`'s are not.
