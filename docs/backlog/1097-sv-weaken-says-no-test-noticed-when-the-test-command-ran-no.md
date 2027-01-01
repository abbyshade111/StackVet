# sv weaken says no test noticed when the test command ran no test

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found** while trying Tududi (backlog 1075; ADR-190, Later, 1 January 2027): with `test = "true"`, which runs nothing and passes, `sv weaken` said "Your tests passed both times" and then "no test noticed" for two checks. Somebody whose test command is broken, or finds no files, would be told that their tests miss something when none ran.

**To do:** when the report the tests write names no test that passed, say that no test ran and stop, as for tests that fail. When there is no report, `sv` cannot know how many ran: say so beside the result, and how to set `test-report`. Show a test made to fool it: a command that passes, prints "42 passed", and writes an empty report.
