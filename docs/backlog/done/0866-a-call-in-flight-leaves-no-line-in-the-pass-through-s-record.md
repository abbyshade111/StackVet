# A call in flight leaves no line in the pass-through's record, and an earlier sealed report still verifies

**Status:** done, 23 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (its items S19 and S22), and built
at their word ("start fixing those, then move to fixing all the other things in the report, in order of priority").

**What happened.**

- **The pass-through (S19).** `av proxy` wrote a call down only once its answer had come. A call being carried out
  when `av proxy` was stopped, or the computer was, left no line, so the one call most worth seeing (a tool that stops
  its watcher just after asking for something) was not in the record. A line that held several messages as a list,
  which the protocol allowed for a time, was read as no message, and a line longer than 4 MiB was passed on unread,
  with nothing in the record to say so in either case. And three things were held without limit: a line with no end,
  over standard input and output; a chunk's size line with no end, over HTTP; and an event of many lines.

- **The seal (S22).** A seal says a report is the tool's and unchanged. Last week's report, copied back over today's,
  is both, so `sv`, `cv`, and `av` each said it held, and `sv explain` and the MCP server offered it as the app's last
  report.

**Built,** 23 December 2026 (ADR-159 and ADR-034, Later, of that day).

- `av proxy` writes a line when a call is asked, before it passes the call on, and the line written when the answer
  comes carries the same number. A report counts a call asked with no answer written down as that, by run and by tool,
  and says the record does not hold whether the tool server carried it out. A record from before, and a reader from
  before, read as they did: the asked line has no `answer`, which an older reader takes as not a call.

- A list of messages is read, each call and each answer in it. A line too long to read is passed on as it arrives,
  never held whole, and a line of the record says one went by unread, from the tool or from the server; a report gives
  the count.

- No more than 10,000 calls are kept waiting for an answer, a chunk's size line is read up to 8 KiB, and an event up
  to 4 MiB; past any of them the bytes still go on and `av` stops reading. An answer over HTTP too long to read is
  recorded as answered some way `av proxy` does not read, not as never answered.

- Beside the report key, each tool keeps the seal of the newest report it sealed in each folder (`newest-seals`, the
  owner's alone). A report whose seal holds, in its own folder, with a newer one kept is an earlier report put back:
  `sv` does not offer it as the app's report, and `cv verify` and `av verify` say so and exit 1.

**How it was checked.** Each guard broken on purpose and its tests read, then put back: with no asked line written,
lists read as nothing, the reader passing over every asked line, and the three limits taken off, 13 tests fail; with
the newest seal never looked at, 4.

**What is not done.** Whatever can write the folder the key is in can remove or rewrite what is kept there, as it can
use the key: this tells an old report copied back by accident, or by something without that reach, and no more. A
report sealed before this was built has nothing kept, and reads as it did. The timeline shows a call asked and not
answered at the time it was asked. `av proxy` still passes on, unread, a message too long to read; only the fact is
recorded.
