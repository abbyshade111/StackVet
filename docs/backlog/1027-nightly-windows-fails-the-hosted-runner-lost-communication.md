# Nightly: Windows fails: the hosted runner lost communication with the server

**Status:** open

Recorded by the nightly CI routine on 29 December 2026. This routine records; it does not fix.

**What failed.** The Windows workflow on push of 4449894 (the merge of #2989), https://github.com/abbyshade111/StackVet/actions/runs/52329861909, at 15:49 UTC on 28
December. The `windows` job stopped with no failed step and no test counts; its only annotation said:

    The hosted runner lost communication with the server.

So the test suite did not finish; nothing about the code was learned from this run.

**Was it there before.** No. The next two Windows runs, e92070c and ecc2fe3, passed within twenty minutes, on code
that included 4449894. #2989 changed a note about the mutants schedule, so it is very unlikely to be the cause.

**What to do.** Nothing unless it comes back. If the runner is lost again, look at whether the Windows suite runs out of
memory (the message names CPU or memory starvation as one cause); otherwise close this as a runner fault that passed.
