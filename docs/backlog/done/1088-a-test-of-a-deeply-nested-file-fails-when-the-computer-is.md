# A test of a deeply nested file fails when the computer is busy

**Status:** done, 2027-01-01

**Found,** on 31 December 2026, in a run of the whole suite for backlog 1074. `mcp::deep_file_tests::a_check_over_a_file_nested_nine_hundred_levels_deep_is_answered` failed, since the check did not finish within the 50 seconds the MCP server allows.

**What was seen.** Run again by itself three times, it passed each time, in 24, 35, and 24 seconds, with a load of about 15 on eight processors. So it uses half its time or more at best, and any busy moment ends it.

**What to do.** Find out first where the time goes: in the file nested 900 levels deep, in the one of 20,000, or in the example app around them. If reading a deep file is slow in itself, that is the fault to fix, since a person's own app would meet it.
If it is only that a build made for tests is slow, give the test a smaller app or a longer limit, and say which. The limit a person meets should not change to make a test pass.

**Order,** it waits on no other item.

**Built,** on 1 January 2027. The time went into `sv` itself, over one line of 900 joined names, and not into the file of 20,000 levels, the app around them, or the test. To tell whether a name in a Python file stands for fixed text, `sv` looked for the function around each use from the top of the file, and gathered all that the function binds, once for every use. So the same line inside a function took longer still (18 seconds for 450 names), and names each built from the one before never came to an end. Found on the way: `x.append(",".join(x))` in a function crashed `sv`, with no report.

Each function is now found once, and each answer kept. The findings are the same, to the letter, over 1,722 files of real Python and 1,400 made ones. The three shapes are in the set of hostile folders all three programs are held to. The test and the time limit are as they were: the check the test makes now takes one or two seconds here, where it took 16.
