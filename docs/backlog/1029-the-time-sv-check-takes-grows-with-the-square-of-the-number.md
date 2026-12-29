# The time sv check takes grows with the square of the number of projects in the folder

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found** on 29 December 2026 while building backlog 0891's second half, with a folder made for its trial. It is older than that change: the program from before it takes as long.

**What happens.** Folders each holding one `package.json` and nothing else, checked with `sv check` in a debug build (a release build is faster, and was not measured): 300 took 9 seconds, 600
took 33, and 1,200 had not finished after a minute. Twice the projects take four times as long. A large workspace has a few hundred packages, and a repository of examples can have more.

**What to do.** Find what goes through all the projects once for each project, and make it look once. Measure in a release build first, since that is what people run. Then add a folder of many small
projects to the hostile folders (backlog 0879), so that it cannot come back unseen.
