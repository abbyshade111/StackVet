# stackvet.toml has no way to name a page meant for everybody

**Status:** done, 2026-12-28

**Found** while building the item on V8.2.1 and routes left unasked (1002). It waits on the owner's word, because it adds a setting
and changes what can make a credit whole.

**What happens.** `[stack.run.users]` names the pages only a signed-in user should see (`private`), those only an admin
should (`admin`), and some actions. A page meant for everybody, such as a price list, cannot be named, and so it is a route
nothing asked about for as long as the app has it, and V8.2.1 stays *checked in part*. A `POST` that fits none of the
actions is the same.

**What could be done.** A list, `public`, of the pages the owner means for everybody. `sv` would ask for each as somebody
not signed in, and a page so named would no longer be one nothing asked about. **What could fake it:** the AI coding tool
that wrote a private page could list it as public, so the report would have to show the list as the owner's to confirm.

**The owner's choice, 28 December 2026.** Asked "Should `stackvet.toml` get a list of pages meant for everybody, which counts
once you confirm it?", with the recommendation to add it, the owner answered "Build the public list". How is ADR-176.

**Order,** the question in `sv review` is built after 0993.

**Built, 28 December 2026.** `[stack.run.users] public`, confirmed in `sv review`, which shows for each page the route it
stands for and any check written there; asked for in the run as somebody not signed in; and listed in the report with whose
word it is (ADR-176). A `POST` that fits none of the actions still cannot be named, as nobody can say by looking at a page
that anybody may send it: V8.2.1 stays *checked in part* for an app with one nothing asked about.
