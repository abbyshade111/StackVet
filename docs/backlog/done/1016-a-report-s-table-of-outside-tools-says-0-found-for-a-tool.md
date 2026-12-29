# A report's table of outside tools says 0 found for a tool whose findings were folded under StackVet's own

**Status:** done, 2026-12-29

**Found,** trying backlog 0896 on a small app on 29 December 2026.

**What happens.** The app had one `eval`. StackVet's own rule, Bandit, and Semgrep all found it, and the report folds the two
tools' findings under StackVet's, which is right. The table of outside tools then says Semgrep found 0 and agreed on 0, so a
reader takes it to have found nothing. The table counts `also_reported_by` and not `also_on_this_line`, where these are kept.

**What to do.** Count a tool's folded findings too, in `outside_tools` in `crates/sv-report/src/lib.rs`, under "agreed with
StackVet" or in words that say what they are.

**Built,** 29 December 2026: "found" counts a tool's findings wherever the report lists them, and the section says so. They are
not counted as agreeing, since the report lists them as problems of their own. Two more things were wrong with the column of
agreement, and are put right: its heading said "with StackVet" where the other check could be a second tool, and a tool two of
whose own rules named one problem was said to agree with itself.
