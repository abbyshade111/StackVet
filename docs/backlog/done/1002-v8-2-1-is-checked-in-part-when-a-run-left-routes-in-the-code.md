# V8.2.1 is checked in part when a run left routes in the code unasked

**Status:** done, 2026-12-28

**The owner's choice, 28 December 2026.** Asked "Should V8.2.1 drop to 'checked in part' when a run leaves some routes
unasked?", with the recommendation to do it because the requirement covers every function, the owner chose "Make it
checked in part".

**What happens.** V8.2.1 asks that only people with permission can use each function of the app. Its credits rest on the
pages `stackvet.toml` names, and can be whole while the report lists routes in the code that nothing asked about.

**What to do.** When the app was run and at least one route read in the code was left unasked, every credit a check of the
running app gives for V8.2.1 is in part, and says how many routes were left. The report and `sv run` agree. The asking done
last, as somebody not signed in, does not count as asking: it says nothing of who else may use the page. The section's
advice, "name it in stackvet.toml", is true only of private and admin pages and a few actions: put it right.

## Done, 28 December 2026 (cloud session funny-thompson)

While a run leaves any route read in the code unasked, each credit a check gives for V8.2.1 is in part and says how many
were left, in `sv run` and `sv report` alike (ADR-173, Later). The section's advice now says what `stackvet.toml` has a place
for: a page for signed-in users, or for admins. A page meant for everybody still has none (1003).
