# Let sv weaken try a page about one record, at the address of a real one

**Status:** on hold: the owner's word on the six choices in ADR-192

**Why.** `sv weaken` got an answer for 19 of the 20 pages it tried on two public apps, and could try only 20 of 129 sign-in checks. 57 of the rest are pages about one record, such as `/topic/5/edit` (ADR-190).

**What is proposed** is in ADR-192, with what was measured first: the app's own setup names one real record of each kind in `stackvet.toml`, and `sv` fills in the pages that begin the same way.

**Waits on the owner's word** on the six choices there. Not to be built before that.
