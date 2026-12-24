# An app that needs a database cannot be started

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 3). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it widens what `sv` runs and
needs a decision record and the owner's word.

**What happens.** The helpers `sv` can start beside an app are mail, sign-in, a model, and a browser. An app that
needs PostgreSQL or Redis does not start, so none of the running-app checks run, and most real apps need one.

**What to do.** A short list of official database images as helpers, each fenced as the others are (no network, a
throwaway volume). Large.
