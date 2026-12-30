# A long manifest that repeats itself takes cv minutes to fingerprint

**Status:** done, 2026-12-30

**Found,** checking backlog 0905 against the real Helm on 30 December 2026.

**What happens.** `cv check` on one file of 250 Deployments, 5,300 lines, as `helm template` writes for a large chart, took 88
seconds in a debug build: 500 lines took half a second, 1,000 took 1.6, and 2,000 took 6. A sample of the running program was in
`sv_check::review::line_fingerprint`, which for each finding works out the reaching lines of every earlier line that reads the
same. A release build was not measured. It was so before backlog 0905.

**What to do.** Give a file's findings their fingerprints in one pass, as `fingerprints` beside it does for `sv review` since
backlog 0675. The fingerprints must not change, since what a person recorded is found by them: hold the two ways to the same
answers on a file that repeats itself.

**What it turned out to be.** Two causes, not one. Each finding's fingerprint went through every earlier line that reads the
same, as this item says; and `cv` asked for the fingerprints one finding at a time, so the whole file was read and masked
again for each. The lines that read the same are now worked out together, and a file is read once for all its findings, `cv`'s
own and the outside tools'. The manifest of 5,300 lines takes 0.4 seconds in a debug build. No fingerprint changed.
