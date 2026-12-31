# Teach sv weaken Express, and then decide about owner checks

**Status:** claimed by the sv weaken session on the Mac, 31 December 2026

**Asked for,** by the owner's choices of 30 December 2026 (ADR-190): Flask and Django first, then Express, and then a decision about owner checks ("is this note yours?") with real results to look at.

**Order,** by the same choices: after `sv weaken` has been tried on public apps nobody here wrote, which has an item of its own.

**Order,** after 1089, by the owner's choice of 31 December 2026 (ADR-192): Express apps have the same kind of address, so they would meet the same limit.

**What to do.** In Express a sign-in check is often an argument between the path and the handler (`app.get('/notes', requireAuth, handler)`), which `route_guards` already reads. Take that argument out, prove it as for Flask, and pass over
`app.use(requireAuth)`, which guards more than one page. Then put the decision about owner checks to the owner, with what the runs on real apps showed.
