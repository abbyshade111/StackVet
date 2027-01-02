# AgentVet reads its records by string key in 265 places, so a misspelled key compiles and reads as not there

**Status:** done, 2027-01-02

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only (tests left out). Filed at the owner's word.

**What happens.** A line of the hook record, the transcript, the pass-through's record, and the build-loop record is
read as loose JSON, by the name of each key: `line["event"]`, `line.get("session")`. `av-record` does this in 265
places, with 74 different key names; the key `event` alone is compared to a word in 37. The most are in
`crates/av-record/src/hook_record.rs` (77), `crates/av-record/src/timeline.rs` (26),
`crates/av-record/src/transcript.rs` (25), `crates/av-record/src/build_loop.rs` (19),
`crates/av-record/src/passthrough.rs` (17), and `crates/av-record/src/asked.rs` (16).

**Why it matters.** A key spelled wrong where it is read still compiles, and reads as "not there". In a record,
"not there" often means "nothing happened", so a slip can make a report say less than the record holds, quietly.
Only a test catches it, and only where one looks. Backlog 0907 met this on the day this was filed: the two words the
hook writes and the reader reads were made constants by hand for this reason, and one limit turned out to be tested
only through the reader, which applied the same limit and so hid a fault in the writer.

**What Rust offers.** A record line can be a type: a struct for the line, and an enum for the kind of event, filled
by `serde` (already a dependency). A field spelled wrong then fails the build. A `match` on the enum must name
every kind of event, so a new kind cannot be forgotten by a reader.

**What to do,** a reader at a time, smallest first, each in a pull request of its own:

1. **The hook record's line as it is read.** One type for a line read back, with every field that may be missing
   marked so, and every reader in `av-record` taking that type. The writer is left alone at first.
   **Part status:** done, 2027-01-02
2. **The writer.** The hook then builds its line from the same type.
   **Part status:** done, 2027-01-02
3. **The transcript, the pass-through's record, and the build-loop record,** in turn.
   **Part status:** done, 2027-01-02

**What must not change, and a test for each.**

- **Old records still read.** A record written by any earlier release must read as it does today: a missing field
  is absent, never an error that drops the line. An unknown field is kept out of the way, never a failure.
- **The chain is over the bytes as written.** The chain's hash is taken over a line's exact text. Nothing may read a
  line into a type and write it back before hashing: the order of keys or the spacing would change, and every
  earlier record would then fail its own check.
- **A line that is not what it should be is still said to be so.** Today a malformed line is counted and reported.
  A typed reader must do the same, not skip it.
- **What a tool sends is someone else's shape.** The hook's input comes from Claude Code and may gain fields at any
  release; that side stays tolerant.

**Not measured:** how many of the 265 places a typed line would remove, and whether any reader relies today on a
key being read two ways. The count is of the patterns `name["key"]` and `.get("key")`; a key read another way is not
in it.

**Part 1, 2 January 2027.** `HookLine`, in `crates/av-record/src/hook_line.rs`, is a line of the hook record as it is read, and the thirteen files of `av-record` that read one take it. ADR-122 has the entry, with what was checked.
Counted over program code by the two patterns above and the constants used as keys, `av-record` went from 296 places to 178; the rest are the writer's and the other records'. No reader was found to rely on a key being read two ways.
What an edit to part 2 should know: a test (`every_key_the_hook_writes_has_a_field_here`) holds the writer's keys to the type's fields both ways until the writer builds its line from the type; the chain is still over the loose value, and the type has no `Serialize`, so that nothing can hash one.

**Part 2, 2 January 2027.** The hook builds its line from `HookLine` too (`hook_record::made_of`), and `HookLine::written` is the one way out of the type. The thirteen constants that held the names of keys are gone: a name is written once, in the type.
ADR-122 has the entry, with what was checked. The type can now be written, which part 1 kept it from, so what holds the chain to a line's own text is a test (`the_chain_is_over_what_the_line_holds_and_not_over_what_is_read_of_it`) and no longer the lack of a way to write one.
What an edit to part 3 should know: `hook_record::append` still takes a loose value, because the pass-through's record is written through it.

**Part 3, 2 January 2027.** `ProxyLine` (`crates/av-record/src/proxy_line.rs`) is a line of the pass-through's record, written and read; `TranscriptLine` (`crates/av-record/src/transcript_line.rs`) is a line of the transcript, read only; and the build-loop record has one list of its names, used both ways (`Kept`, in `crates/av-record/src/build_loop.rs`). ADR-159, ADR-076, and ADR-122 have the entries, with what was checked.
No reader of the four records reads a line by the name of a key any more. Counted over program code by the two patterns above, 91 places are left in `av-record`, down from 167 at the end of part 2. They read other things: what a tool hands the hook, the messages of a tool server, a checkpoint, the owner's word on a task file, the files as they stood when a turn began, and a report `sv` wrote; and a few are not keys at all.
