# Teach sv weaken Express, and then decide about owner checks

**Status:** claimed by the sv weaken session on the Mac, 31 December 2026

**Asked for,** by the owner's choices of 30 December 2026 (ADR-190): Flask and Django first, then Express, and then a decision about owner checks ("is this note yours?") with real results to look at.

**Order,** by the same choices: after `sv weaken` has been tried on public apps nobody here wrote, which has an item of its own.

**Order,** after 1089, by the owner's choice of 31 December 2026 (ADR-192): Express apps have the same kind of address, so they would meet the same limit.

**What to do.** In Express a sign-in check is often an argument between the path and the handler (`app.get('/notes', requireAuth, handler)`), which `route_guards` already reads. Take that argument out, prove it as for Flask, and pass over
`app.use(requireAuth)`, which guards more than one page. Then put the decision about owner checks to the owner, with what the runs on real apps showed.

**Changed on the way, by the owner's choice of 31 December 2026:** a check on a whole group of pages is taken out too, one at a time. In five public Express apps about 41 checks were on a group and 22 on a page of their own, so passing over the groups would have left most of them out (ADR-190, Later).

**Built, 31 December 2026:** Express is read in JavaScript and TypeScript, checks on one page and on a group of pages are taken out and judged, and an app that an error stopped is no longer taken for one whose test failed. Tried on a stand-in for Express in a real container, not on a real app yet.

**First of what is left: try it on public Express apps nobody here wrote,** with the owner's word on each download, the code and then its packages. The rules for choosing were written down before any was looked at: two apps, from GitHub's own search by the topics `express` and `expressjs` in JavaScript and TypeScript, in
order of stars; apps a person would run, with a license that allows it; tests of their own for the server's code; at least three `GET` routes with a sign-in check between the address and the handler, by whatever name; able to run in one container. By those, Tududi and Nexus Terminal come first. Write down what
is expected before each run.

**After that, put the decision about owner checks to the owner,** with what those runs showed.

**Read, not run, 31 December 2026:** Tududi v2.2.1 and Nexus Terminal v0.9.27. 29 of 103 sign-in checks could be tried, 23 of them on a group of pages, none at a wrong address, and 26 were not said at all (ADR-190, Later).

**Put right because of it, 31 December 2026:** an address handed to a function is followed, a check whose name only looks like one is tried, and a group at two addresses is named by the one that has a page to ask for (ADR-190, Later).

**Run, 1 January 2027:** Tududi. Two of its twelve checks gave a real answer, both on a group of pages: a test notices one, and none notices the other (ADR-190, Later).

**Left:** the decision about owner checks, with these results in front of the owner; then Nexus Terminal, whose packages need the owner's word, and Express apps that were not looked at while building.

**The decision about owner checks, 1 January 2027:** the owner agreed with all seven choices of ADR-196. Step 1 (ask, with nothing taken out) comes first, then a count of how many owner checks could be taken out cleanly, then step 2. Nexus Terminal comes after those. Tried by hand first on Healthchecks, FlaskBB, and Tududi: in Healthchecks no test would notice the owner check gone at 4 of 64 places.

**Step 1 of ADR-196 built, 2 January 2027:** `sv weaken` asks for every page about a record as a second person, with nothing taken out, and puts what it sees as a question. On Healthchecks it called no page open in the published app, and 27 with the owner comparison switched off (ADR-196, Later). The owner asked for a stop here.

**Left, each on the owner's word:** the count of how many owner checks could be taken out cleanly; step 2; Nexus Terminal; and Express apps that were not looked at while building.
