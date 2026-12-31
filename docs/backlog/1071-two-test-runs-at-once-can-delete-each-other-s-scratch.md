# Two test runs at once can delete each other's scratch folders

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found** on 30 December 2026, building backlog 0892: three runs of `sv-check`'s tests side by side, with nothing in the code broken, and `advisories_grown_old_tests.rs` failed with an app that had no packages in it.

`Scratch` (`crates/sv-frameworks/src/scratch.rs`) names its folder by the name it is given and a count that starts at 0 in every process, and removes whatever is there first. Two processes given one name take the same folder, and each deletes the other's files. Some callers put
the process's number in the name themselves, and most do not. Backlog 1032 met the same thing in the hostile-folder tests and mended it there alone. Two sessions testing on one computer, or two test programs of one run, can meet it, and what they see is a failure that has nothing to do with their change.

**Fix.** Have `Scratch::unmade` put the process's number in the name, once, for every caller. A folder an earlier run left behind is then no longer cleared by the next, so look at what a failed run leaves, which is kept on purpose.

**Shown to work when** two processes given one name hold two folders, and taking the number out makes that test fail.

**Record.** None: test code only; `sv` itself does not change.
