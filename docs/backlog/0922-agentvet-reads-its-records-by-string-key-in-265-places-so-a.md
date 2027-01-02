# AgentVet reads its records by string key in 265 places, so a misspelled key compiles and reads as not there

**Status:** partly done: part 1 is under way, and parts 2 (the writer) and 3 (the other records) are open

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
   **Part status:** claimed by cloud session funny-thompson, 2027-01-02
2. **The writer.** The hook then builds its line from the same type.
   **Part status:** open
3. **The transcript, the pass-through's record, and the build-loop record,** in turn.
   **Part status:** open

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
