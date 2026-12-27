# Changed lines in av-record's plain.rs that no test noticed, from the first weekly run

**Status:** claimed by cloud session funny-thompson, 2026-12-27

**Found,** 26 December 2026, by the first run of the weekly Mutants workflow (backlog 0881; ADR-170), started by hand
on `main` at commit `5d52ec71d`: https://github.com/abbyshade111/StackVet/actions/runs/52000916887. The list was read
from the jobs' logs.

**What happens.** The run made one small change at a time to `crates/av-record/src/plain.rs` and ran `av-record`'s
tests after each. 66 changes survived: every test still passed. Each line below is the line and column, the change
made there, and the function it is in.

```
36:52: replace * with + in sha256
36:52: replace * with / in sha256
45:26: replace - with / in sha256
45:48: replace ^ with & in sha256
45:48: replace ^ with | in sha256
45:54: replace - with / in sha256
45:77: replace ^ with & in sha256
45:77: replace ^ with | in sha256
45:84: replace - with / in sha256
45:90: replace >> with << in sha256
46:26: replace - with / in sha256
46:48: replace ^ with & in sha256
46:48: replace ^ with | in sha256
46:54: replace - with / in sha256
46:76: replace ^ with & in sha256
46:76: replace ^ with | in sha256
46:83: replace - with / in sha256
46:88: replace >> with << in sha256
47:24: replace - with / in sha256
49:35: replace - with / in sha256
54:40: replace ^ with & in sha256
54:40: replace ^ with | in sha256
54:61: replace ^ with & in sha256
54:61: replace ^ with | in sha256
55:25: replace & with ^ in sha256
55:25: replace & with | in sha256
55:30: replace ^ with & in sha256
55:30: replace ^ with | in sha256
55:33: delete ! in sha256
55:36: replace & with ^ in sha256
55:36: replace & with | in sha256
61:40: replace ^ with & in sha256
61:40: replace ^ with | in sha256
61:61: replace ^ with & in sha256
61:61: replace ^ with | in sha256
62:26: replace & with ^ in sha256
62:26: replace & with | in sha256
62:31: replace ^ with & in sha256
62:31: replace ^ with | in sha256
62:36: replace & with ^ in sha256
62:36: replace & with | in sha256
62:41: replace ^ with & in sha256
62:41: replace ^ with | in sha256
62:46: replace & with ^ in sha256
62:46: replace & with | in sha256
88:20: replace - with + in utc_time
88:33: replace + with * in utc_time
88:33: replace + with - in utc_time
88:48: replace - with + in utc_time
88:48: replace - with / in utc_time
90:42: replace - with + in utc_time
91:23: replace + with - in utc_time
92:31: replace + with - in utc_time
93:23: replace < with <= in utc_time
93:49: replace - with + in utc_time
93:49: replace - with / in utc_time
94:37: replace + with * in utc_time
94:37: replace + with - in utc_time
106:5: replace refuse_link -> Result<()> with Ok(())
143:9: replace <impl std::fmt::Display for Remedy>::fmt -> std::fmt::Result with Ok(Default::default())
172:25: replace match guard meta.file_type().is_symlink() with false in create_each
199:13: replace quiet::<impl Drop for Shown>::drop with ()
211:69: replace == with != in quiet::hide_typing
213:27: replace &= with |= in quiet::hide_typing
213:30: delete ! in quiet::hide_typing
215:86: replace == with != in quiet::hide_typing
```

**Read first.** 45 of the 66 are in `sha256`, and a test does hold it, in another crate: `sv-cli` reads the function
under its old name (`pub use av_record::plain::sha256` in `crates/sv-cli/src/bundle.rs`), and its test
`sha256_matches_the_published_test_vectors` checks it against the published digests. The weekly run does not run
`sv-cli`'s tests for a change in `av-record`, so it cannot see that. Moving that test beside the function, into a
sibling test file here, would settle all 45 at once and leave `sv-cli` nothing to hold.

**What is not known.** The lines were not read one by one. The run tests a change with `av-record`'s own tests only,
so some of these are lines a test in `av-cli` or `sv-cli` notices, and some may be changes that make no difference to
what the code does. A survivor is evidence that a test is missing, not that the code is wrong.

**What to do.** For each line, make the change by hand, or run `cargo mutants --package av-record --file
crates/av-record/src/plain.rs`, and see that no test goes red. Then either write the test that does, in a sibling test
file, or say here why the change makes no difference. Start with the lines that decide what a record says of a claim.
The next weekly run shows what is left.
