# An app that needs a database cannot be started

**Status:** done, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 3). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it widens what `sv` runs and
needs a decision record and the owner's word.

**What happens.** The helpers `sv` can start beside an app are mail, sign-in, a model, and a browser. An app that
needs PostgreSQL or Redis does not start, so none of the running-app checks run, and most real apps need one.

**What to do.** A short list of official database images as helpers, each fenced as the others are (no network, a
throwaway volume). Large.

**The owner's choice, 26 December 2026.** Asked, with a recommendation for each item that waited on a decision, the owner answered "I agree with all of your recommendations." The recommendation here was: yes, a short list of official database images as helpers, each fenced
as the other helpers are. It widens what `sv` runs, so its decision record is written as proposed in the claim.

**Built, 28 December 2026.** `services = ["postgres", "redis"]` under `[stack.run]` starts an empty one of each named beside the
app, fenced and hardened as every helper is, with its data in memory, and tells the app where it is (ADR-177). The app starts only
once each answers; one that does not leaves everything that needs the app *not assessed*, with the database named. The preflight
says when a dependency file names one that `services` does not, and so does the reason when an app stops for want of one. Other
databases are 1009.
