# The merge script puts main's entry inside one the branch made longer

**Status:** done, 30 December 2026

**Found,** merging `main` at 52920d183 into the branch commit fed120520 (backlog 1032) on 30 December 2026.
`tools/merge_main.py` said it had settled `docs/adr/ADR-157.md`, and it had put the entry for backlog 1058 in the middle of the
entry for backlog 1032. All of the older entry from "What the build settled" on then stood under 1058's heading. It was seen by
reading the result, and put right by hand in the merge commit 99f85981a. Neither Git nor any check said a word.

**Why.** The branch had made the last entry of the file longer, and `main` had added a new entry after it. Git's conflict block
then holds only the end of the older entry on the branch's side, and its base is empty. An empty base is all the script asks for
before it puts `main`'s text first.

**What to build.** Text on either side that goes on with the entry above the block stays with that entry, and new entries come after
it, `main`'s first. Where that cannot be told from the text, the file is left for a person and the script says why. What the script
settles rightly today comes out the same, to the byte.

**The test.** One that rebuilds this case and holds each heading to its own text. It must fail on the script as it is.

**Done,** 30 December 2026. `tools/merge_main.py` cuts each side's text at its headings, and puts what goes on with the entry above the
block before any new entry, so every line stays under the heading its own side had it under. A heading inside a code block is not one. It
leaves the file for a person, and now gives the reason, where the branch goes on with a list item and `main` starts another, where both
sides put a new heading above the same text, where two conflicts stand with nothing between them, and where one side holds half of a code
block.

**What was measured.** Every Markdown conflict in the repository's 4,500 merges was settled again by the old script and the new: 786 of them. Of
those, 584 come out the same to the byte, and 191 are left for a person by both. In the other 11 the merge as committed was not what the old
script gives. Five are now settled with the entry kept whole, four of them exactly as committed (this case is one) and the fifth with a table's
rows in another order. Six are now left for a person: in each the old script put the end of a list item under another item.

**The tests** are in the script's self-test, which `crates/sv-cli/tests/merge_main.rs` runs. The one that rebuilds this case fails on the old
script. Nineteen changes were made to the new lines in turn, and the self-test failed for each.

**Not done.** A heading underlined with `===` or `---` is not read as one. Where Git finds no conflict it merges by itself, and the script
looks at nothing.
