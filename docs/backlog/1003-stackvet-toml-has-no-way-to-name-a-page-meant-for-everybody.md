# stackvet.toml has no way to name a page meant for everybody

**Status:** open

**Found** while building the item on V8.2.1 and routes left unasked (1002). It waits on the owner's word, because it adds a setting
and changes what can make a credit whole.

**What happens.** `[stack.run.users]` names the pages only a signed-in user should see (`private`), those only an admin
should (`admin`), and some actions. A page meant for everybody, such as a price list, cannot be named, and so it is a route
nothing asked about for as long as the app has it, and V8.2.1 stays *checked in part*. A `POST` that fits none of the
actions is the same.

**What could be done.** A list, `public`, of the pages the owner means for everybody. `sv` would ask for each as somebody
not signed in, and a page so named would no longer be one nothing asked about. **What could fake it:** the AI coding tool
that wrote a private page could list it as public, so the report would have to show the list as the owner's to confirm.
