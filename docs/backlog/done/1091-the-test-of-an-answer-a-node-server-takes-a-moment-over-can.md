# The test of an answer a Node server takes a moment over can lose it on a busy machine

**Status:** done, 2026-12-31

**Found,** on 31 December 2026, running `sv-run`'s own tests with Docker on a cloud session's four processors, for backlog 1086.

**What happens.** `an_answer_a_node_server_takes_a_moment_over_still_arrives` in `crates/sv-run/src/docker/probe_tests.rs` starts a Node server, sleeps two seconds, and asks it one question. Among the crate's 236 tests it failed once with "no answer: the reply was dropped while the server worked on it". Alone, straight afterwards, it passed three times out of three.

**The likely cause, not proved.** Two seconds may not be enough for Node to be listening while many tests start containers. The test then blames the way `sv` asks for a server that was not up yet.

**What to do.** Wait until the server says it is listening, for as long as other tests wait, and only then ask. The test must still go red when the reply really is dropped: put back the way of asking that lost it (`echo | nc`), and see it fail. If it still fails under load after that, the fault is in how `sv` asks, and matters more than the test.

**Order,** it waits on no other item.

**Built,** on 31 December 2026. The cause was as supposed, as near as can be told: Node's first start on this computer took 2.6 seconds, and the old test, given a server that listens late, fails with the same words. The way `sv` asks was not at fault, and putting `echo | nc` back still turns the test red. Four browser tests slept in the same way and no longer do. One of them asked whether the app reaches the browser's control port before showing that the browser was there, so a slow browser would have passed it; it now shows that first.
