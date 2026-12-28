# Routes the manifest does not name are never asked for

**Status:** done, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is new evidence and needs
a decision record and the owner's word on how it is tiered.

**What happens.** The checks of who may see what ask for the paths `stackvet.toml` lists. The AI coding tool writes
that list, so a path it left out is never tried. Next.js, SvelteKit, and Remix have no reader of routes at all.

**What to do.** List the routes found in the code that nothing asked about, in the report, and ask for each without
signing in. Add readers for the three frameworks. Medium to large.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, starting with the report listing the routes found in the code
that nothing asked about; asking for each without signing in, and the three frameworks' readers, follow. How the
new evidence is tiered goes in a decision record written as proposed in the claim.

## Part one built, 28 December 2026 (cloud session funny-thompson)

The report lists the routes in the code that no request of the run reached, and reads the routes of Next.js, SvelteKit, and
Remix (ADR-173, points 1, 3, 4, and 5). Found while building it, and fixed: a key written beside a route or in its address
was shown whole in `report.html` and `sv questions`.

## Done, 28 December 2026 (cloud session funny-thompson)

Part two: `sv report --run` asks once for each listed route a plain request can reach, as somebody not signed in, after
everything else, and the list says what each answered (ADR-173, point 2). Whether a route nobody asked about should make the
V8.2.1 credit *checked in part* is a question for the owner, and is not decided by this.
