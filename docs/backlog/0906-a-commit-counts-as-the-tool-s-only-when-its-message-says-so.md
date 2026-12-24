# A commit counts as the tool's only when its message says so

**Status:** claimed by the cloud session of the 23 December review (claude/funny-thompson-4fr82v), 24 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, AgentVet 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it changes what a claim
rests on and needs a decision record.

**What happens.** `av` takes a commit as the tool's from a trailer in the message, which is the tool's own word. The
hook already notes each commit command the tool ran.

**What to do.** Join the commits the hook noted to git's list, so whose commit it was rests on the harness's record
and not on the message. Small to medium.

**Looked at, 24 December 2026, and not built: the join as written would not be sound.** The hook notes a commit on the
line of each command that commits (`hook_record::note_head`), and its own words are that the note "says where the
branch stood when the hook looked, not what the command did". A `git commit --dry-run`, or a commit command that made
no commit and still ended without an error, leaves a note that names the commit that was already there, which may be a
person's. Taking every noted commit as the tool's would then put a person's commit down as the tool's.

**Two ways to make it sound, for whoever builds it to choose between.** (1) Have the hook note the commit before the
command as well as after, on the line it already writes before a command, and take a commit as the tool's only when
the two differ. This changes what the hook writes, so it wants a Later entry on ADR-122. (2) Change nothing the hook
writes, and take a noted commit as the tool's only when git's time for it falls between the line before the command
and the line after. Git's time can be set by whoever commits, so this is weaker, and `git_changes` would have to read
the time of every commit, where it reads it only for a commit whose trailer names a tool. Either way one function
should mark the commits once, since six readers ask whether a commit is the tool's (`tool_behavior`, `held`,
`timeline`, `owner_sealed`, and `groups`).
