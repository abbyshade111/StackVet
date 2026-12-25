# The permission mode a session ran in is not recorded

**Status:** claimed by cloud session funny-thompson, 2026-12-25

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 4). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it adds a field to the
hook's record and needs a decision record.

**What happens.** The hook is handed the mode (ask every time, accept edits, skip all asking). A report that says "no
asking on record" cannot say whether that was because nothing needed asking or because asking was off.

**What to do.** Record the mode with each session and say it in the report beside the askings. Small.

**Looked at, 24 December 2026, and not built.** A test already holds that the record does not keep the mode:
`before_a_command_a_line_is_kept_with_what_the_line_after_it_holds_and_no_more` in
`crates/av-record/src/hook_record_before_tests.rs` lists a line's fields exactly and says "Nothing else Claude Code
handed over is in it", with `permission_mode` named. So leaving the mode out was chosen, and keeping it changes what
that test expects. That is the owner's to decide, not a session's: the claim made earlier this day was given back.

**The owner's word, 25 December 2026: keep the mode.** Asked, with the recommendation "keep it: it is the name of a
setting, not anything from your work, and it explains most 'no asking' lines", the owner answered "I agree with all
your recommendations, please proceed". So the test that lists a line's fields changes with the record, in the pull
request that builds this, with its decision record.
