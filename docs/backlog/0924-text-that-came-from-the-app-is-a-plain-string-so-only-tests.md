# Text that came from the app is a plain string, so only tests catch a tool-server answer that forgets the fence

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only. Filed at the owner's word.

**What happens.** Text that came out of the app being checked (a file's name, a line of its code, a finding's
words, a setting's value) may hold a sentence written to steer an AI coding tool. Before `sv mcp` or `cv mcp`
hands such text to a tool, it is put inside a fence (`crates/sv-report/src/fence.rs`), and the tool is told that
what is inside is the app's and not an instruction. Both the app's text and StackVet's own words are the same
type, a plain string, so nothing but a test notices an answer that puts the app's text outside the fence. The
fence is applied by hand at each place: about 40 calls, most in `crates/sv-cli/src/mcp/tools.rs`,
`crates/sv-cli/src/mcp/check_text.rs`, `crates/sv-report/src/interview.rs`, and `crates/sv-cli/src/parts.rs`, and
in `crates/cv-cli/src/mcp.rs`.

**Why it matters.** Each new tool, and each new field in an answer, is a new place to forget. Tests hold the
places that exist today (`crates/cv-cli/src/mcp_fence_tests.rs`, and the tests beside `sv`'s server); a field
added later has no test until someone writes one. Program code has 843 fields that are plain strings and 3 types
that wrap one.

**What Rust offers.** A type that wraps a string and can be made only from the app's text, and whose text can be
taken out only by fencing it, or by a function whose name says the fence is being left off and why. An answer to
a tool is then built from two kinds of thing, StackVet's own words and fenced text, and handing over the app's
text bare does not compile. The same idea already guards keys here: a key can be shown only through
`Secret::redact`.

**What to do.**

1. **One type for the app's text,** in `sv-report` beside the fence, with the two ways out.
   **Part status:** open
2. **`cv mcp` first.** It is the smaller server and has one tool: its findings, the settings it read past, and
   the files it names come from the app.
   **Part status:** open
3. **`sv mcp`,** a tool at a time.
   **Part status:** open
4. **Then ask where else it belongs:** a report a person reads is not fenced and need not be, but a brief or a
   prompt handed to an AI coding tool is (`crates/sv-cli/src/brief.rs`, `crates/sv-cli/src/plan.rs`).
   **Part status:** open

**Its limits, to say in the record that builds it.** The type holds only for text that enters as the app's. Text
read from the app and turned into a plain string before it reaches the type is not caught, so the places where
the app's text enters (the scanners, the rule engine's findings, the YAML reader) are where it must be made, and
that is most of the work. The tests that hold the fence today stay.

**A decision record is owed** with the first part: it changes how both servers build an answer, which ADR-166 and
the record of `sv`'s server govern.

**Not looked at:** how many of the 843 string fields hold the app's text. The count of fence calls includes a few
in tests' neighbors and in `sv-run`, which fences a container's output for another purpose.
