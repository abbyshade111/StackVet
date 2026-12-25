# A file changed by a command is not seen as changed by the tool

**Status:** done, 2026-12-25

**The owner's word, 25 December 2026, on the three choices below: as recommended.** Told the assessment and the
three recommendations, the owner answered "I agree with all your recommendations from earlier as well, please proceed
when ready". So: a changed file with no edit of the tool's on record makes the claim "not supported by the record",
never contradicted; a file is fingerprinted by its contents, with a limit; and the snapshot is kept beside the hook
record, outside the app's folder, holding fingerprints and never a name.

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it changes what the hook
writes and needs a decision record.

**What happens.** `av` knows a file changed when the tool used its edit or write tool. `sed -i`, `git checkout`, and a
script change files without either, so "I did not change X" can be borne out when it is false. This is the largest
hole under that claim.

**What to do.** Have the hook write a digest of the tracked files when a turn starts and when it stops, and compare.
Medium.

**Looked at, 25 December 2026, and not built: it can be built without a change to anyone's settings, and three
choices are the owner's.** Read and measured by the cloud session funny-thompson, at the owner's word to assess it
first.

- **No new hook event is needed.** The hook is not run when a turn starts, and adding that event would have every
  person print the hook again. But it is already run before each command or file write, and at the turn's end. The
  first of those in a turn comes before the tool has changed anything in that turn, so the "start" snapshot can be
  taken then, and the "end" one at the turn's end. A turn with no command and no file write changes no file.
- **What it costs.** In this repository (3,870 tracked files, 29 MB), fingerprinting every tracked file's contents
  took 0.12 seconds, so about a quarter of a second for a turn, at its first call and its end. A very large folder
  wants a limit, past which the report says the turn was not compared.
- **It must not ask git to compare.** `git status` can run a program the repository's own settings name (a filter,
  a file watcher), which ADR-032 rules out. `sv` would take the list of files and read them itself.
- **What it can and cannot show.** A file that changed during a turn was changed by something: the tool's command,
  the person in their editor, a formatter, or another session in the same folder. The snapshots cannot say which. So
  a changed file with no edit of the tool's on record can never make "I did not change X" contradicted. A file the
  two snapshots show unchanged is stronger evidence for that claim than the record holds today.

**The choices that are the owner's,** each with what this session would recommend:

1. What "I did not change X" is called when X changed during that turn and the record holds no edit of the tool's
   for it. Recommended: "not supported by the record", with "the file changed during that turn, and the record
   cannot say what changed it". Never contradicted.
2. Whether a file is fingerprinted by its contents or by its size and time. Recommended: contents, with a limit.
   Size and time is faster, and calls a file changed when it was only touched.
3. Where the snapshot is kept. Recommended: beside the hook record, outside the app's folder, holding a
   fingerprint of each path and of its contents and never a name; the record itself gains a line naming only the
   files that changed, cut short and with keys cut, as a file write's line is today.

It needs entries on ADR-122 (what the hook writes) and ADR-159 (what a report says of the claim).

**Done, 25 December 2026.** The hook looks at the files git tracks before a turn's first call and at its end, and
the end line names those whose contents changed. A claim that a file was not changed is "not supported by the
record" when the file changed in that turn with no edit of the tool's on record, and never contradicted for it.
ADR-122 and ADR-159 each have the entry, with what the looks cannot show. **What remains:** it has not been tried in
a real session of Claude Code or on Windows, and nothing yet gathers, in a report without a transcript, the files
that changed with no edit on record.
