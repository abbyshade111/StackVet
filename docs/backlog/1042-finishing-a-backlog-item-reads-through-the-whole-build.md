# Finishing a backlog item reads through the whole build folder

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** closing backlog 1038 on 30 December 2026.

**What happens.** `python3 tools/backlog.py done NNNN` moves the item's file and then goes through every file under the
repository for a path to the old place. It passes over `.git`, `target`, and `node_modules`, but only after listing and
resolving everything in them. With a 25 GB `target` it took over two minutes, against seconds without one. Nothing is
written wrongly; it is only slow, and it looks stuck.

**What to do.** In `moved`, do not go into those three folders at all (`os.walk`, taking them out of the list of folders to
visit). Keep the rule that a link is never followed (backlog 0319), and have the self-test show that a file in `target` is
neither read nor rewritten.
