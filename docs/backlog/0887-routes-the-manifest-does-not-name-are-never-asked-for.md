# Routes the manifest does not name are never asked for

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 1). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is new evidence and needs
a decision record and the owner's word on how it is tiered.

**What happens.** The checks of who may see what ask for the paths `stackvet.toml` lists. The AI coding tool writes
that list, so a path it left out is never tried. Next.js, SvelteKit, and Remix have no reader of routes at all.

**What to do.** List the routes found in the code that nothing asked about, in the report, and ask for each without
signing in. Add readers for the three frameworks. Medium to large.
