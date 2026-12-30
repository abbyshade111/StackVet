# The merge script puts main's entry inside one the branch made longer

**Status:** claimed by kind-mestorf session, 30 December 2026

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
