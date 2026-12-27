# Changed lines in av-record's plain.rs that no test noticed, from the first weekly run

**Status:** done, 2026-12-27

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

**Done,** 27 December 2026. Each of the 66 lines was tried again with `cargo mutants` (27.1.0), against this crate's
own tests and nothing else, after the tests below were written. 63 are now noticed. Three make no difference to what
the code does, and are said here:

- `55:30`, `^` to `|` in `(e & f) ^ (!e & g)`: where a bit of `e` is 1 the second half is 0, and where it is 0 the
  first half is 0, so the two halves never hold a 1 in the same place, and joining them with `^` or with `|` gives the
  same number.
- `62:31` and `62:41`, `^` to `|` in `(a & b) ^ (a & c) ^ (b & c)`: this is 1 where at least two of the three bits are
  1. With two of them 1, one half is 1 and the others are 0. With all three 1, every half is 1, and each of the two
  changed forms still gives 1. All eight cases of three bits were tried by a short script for both changes, and for
  the one above, and each agrees with the line as written.

The next weekly run will list those three again. They want no test: none can tell them apart.

What holds the rest, all in `crates/av-record/src/`:

- **The SHA-256.** The test of the published digests moved from `sv-cli`'s `bundle.rs` to `plain_tests.rs`, beside
  the function, as this item proposed. It holds 42 of the 45 lines.
- **The time.** `plain_tests.rs` sets eighteen counts of seconds against dates worked out apart from this code (with
  Python's `calendar.timegm`), chosen at the days the arithmetic turns on, and then walks every day from 1970 past
  2400 against a calendar written the long way.
- **A link refused, and folders made one level at a time.** A link to a file, to a folder, and to nothing is each
  refused by name with the next step said; a level that is a link is refused as a link, with nothing written through
  it; and folders made before a stop are taken away again.
- **Hiding a passphrase.** Nothing ran this before, since a test has no terminal on standard input. `hide_typing` now
  hands standard input to `hide_typing_on`, which takes the terminal as a value, and `plain_quiet_tests.rs` makes a
  terminal of its own (`openpty`), asserts first that it shows what is typed, and then watches it stop and start
  again. The four `unsafe` blocks outside tests are the same four.

**Not done.** The lines were tried on Linux only. The passphrase tests run on Unix; Windows has no hiding to test.
