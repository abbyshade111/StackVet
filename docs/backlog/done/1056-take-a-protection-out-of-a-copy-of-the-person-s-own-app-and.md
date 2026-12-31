# Take a protection out of a copy of the person's own app and see whether their own tests notice

**Status:** done, 31 December 2026

**Asked for,** by the owner on 30 December 2026.

**Order,** by the owner's word of 30 December 2026: after 0971, 0972, 0975, 0977, 0978, and 0979.

**What it is.** Backlog 0973 takes a protection out of a sample app to see whether `sv` notices. This does the same for the person's own app and the person's own tests: copy the app, take one protection out of the copy (a sign-in check, an owner check, a header), run the app's
own tests on it, and say whether any test failed. A protection no test notices is one that a later change can remove without anybody knowing.

**What it must not do.** Change the person's own folder: only a copy is changed. Call it a pass when no test could be run, when the tests were failing before anything was taken out, or when a removal broke the app so that every test failed.

**Decide first.** The record comes before the code, as `Status: proposed`, and goes to the owner. At least: whether this is its own command or part of a report; how `sv` finds a protection it can take out without breaking the app, and in which languages first; how long it may
take, since the tests run once for each removal; how the tests are run and fenced, as the app's tests already are; and whether it speaks to any requirement at all, or is information only.

**Decided,** 30 December 2026: ADR-190, proposed, holds the plan and the owner's six choices. A trial by hand on two small apps comes first, after backlog
0975 has landed; if more than about a third of the removals end in "could not tell", that goes back to the owner before anything is built.

**Built,** 31 December 2026, for Flask and Django: `sv weaken`, with ADR-190 accepted. The trial by hand ended in "could not tell" for 11 of 24 pages, which went back to the owner, who chose to give a crash an answer of its own
and to go on. Trying it on public apps nobody here wrote, and Express, are items of their own.
