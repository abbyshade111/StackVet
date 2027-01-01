# Text that came from the app is a plain string, so only tests catch a tool-server answer that forgets the fence

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only. Filed at the owner's word.

**What happens.** Text that came out of the app being checked (a file's name, a line of its code, a finding's
words, a setting's value) may hold a sentence written to steer an AI coding tool. Before `sv mcp` or `cv mcp`
hands such text to a tool, it is put inside a fence (`crates/sv-frameworks/src/fence.rs`), and the tool is told that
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
   **Part status:** done, 2027-01-01
2. **`cv mcp` first.** It is the smaller server and has one tool: its findings, the settings it read past, and
   the files it names come from the app.
   **Part status:** done, 2027-01-01
3. **`sv mcp`,** a tool at a time.
   **Part status:** done, 2027-01-01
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

**Built so far,** 1 January 2027 (ADR-197): parts 1 and 2, the other way round from what is proposed above. What is marked
out is the program's own words, not the app's text: an answer takes words written in the program, numbers, and fenced text,
so a string from anywhere else does not compile, and nothing has to be wrapped where it enters. `cv mcp` is built this way.

**Found on the way, and fixed:** `sv mcp` did forget, in two places an app could use, and two more that only an outside
tool's findings reach. A script's opening comment names the library it is a copy of, up to 60 characters of any text, and
Flask takes any text as a route's method. `stackvet_check` gave both as its own words. So did the names a log line logs, and
the title and fix of a second finding on a line. All four go through the fence now.

**Part 3,** the same day: every tool of `sv mcp`, its refusals, and its prompts. Most of what it says is StackVet's own words
read from `data/` while it runs, so there is a piece for text the data folder holds letter for letter, and a few more like it
(ADR-197, Later). Seven more places gave the app's text as StackVet's own, and are fenced now: the build command, two files'
names, a folder's name, and why an install would be refused, in `stackvet_preflight`; and a cookie's name and an outside
tool's rule, in `stackvet_check`.

**For part 4.** `crates/sv-cli/src/brief.rs`, `crates/sv-cli/src/plan.rs`, and the prompts are already built from pieces, since the
server gives them too. At a terminal they are written with no fence, as they always were. What is left is to decide which
of the files a person hands to an AI coding tool should carry the tags, and to look for text that is handed over and is not
built this way.
