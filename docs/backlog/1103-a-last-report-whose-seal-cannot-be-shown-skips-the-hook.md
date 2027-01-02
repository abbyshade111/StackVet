# A last report whose seal cannot be shown skips the hook record's look at where it ended, and nothing says so

**Status:** claimed by cloud session funny-thompson, 2027-01-02

**Found** on 2 January 2027 while building backlog 0923, by reading `crates/sv-cli/src/lib.rs` (`hook_record::earlier_tip`).

**What happens.** Each report keeps where the hook's record ended, and the next one looks whether the record still passes through that place, which is how a record cut short is seen (backlog 0566, ADR-122). `sv` takes that place from the last report only when its seal holds. When there is a last report and its seal cannot be shown to hold, the look is skipped, and the new report doesn't say so. It reads as it does for a first report.

**Why it matters.** Changing one character of the last report is enough to have the look skipped with no word said. Something not looked at must be said to be that.

**What to do.** Tell "no last report" from "a last report whose seal cannot be shown to hold", and have the hook record's section say the second, with why. The same function's neighbor, `tool_behavior::earlier`, reads the last report the same way; see what its section says when it cannot.

**Not looked at:** whether something else in the report already tells the reader, such as the line about an earlier report put back (backlog 0866).
