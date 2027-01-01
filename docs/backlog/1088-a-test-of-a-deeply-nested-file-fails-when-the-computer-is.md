# A test of a deeply nested file fails when the computer is busy

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** on 31 December 2026, in a run of the whole suite for backlog 1074. `mcp::deep_file_tests::a_check_over_a_file_nested_nine_hundred_levels_deep_is_answered` failed, since the check did not finish within the 50 seconds the MCP server allows.

**What was seen.** Run again by itself three times, it passed each time, in 24, 35, and 24 seconds, with a load of about 15 on eight processors. So it uses half its time or more at best, and any busy moment ends it.

**What to do.** Find out first where the time goes: in the file nested 900 levels deep, in the one of 20,000, or in the example app around them. If reading a deep file is slow in itself, that is the fault to fix, since a person's own app would meet it.
If it is only that a build made for tests is slow, give the test a smaller app or a longer limit, and say which. The limit a person meets should not change to make a test pass.

**Order,** it waits on no other item.
