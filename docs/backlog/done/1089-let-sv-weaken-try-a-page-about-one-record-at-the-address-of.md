# Let sv weaken try a page about one record, at the address of a real one

**Status:** done, 31 December 2026

**Why.** `sv weaken` got an answer for 19 of the 20 pages it tried on two public apps, and could try only 20 of 129 sign-in checks. 57 of the rest are pages about one record, such as `/topic/5/edit` (ADR-190).

**What is proposed** is in ADR-192, with what was measured first: the app's own setup names one real record of each kind in `stackvet.toml`, and `sv` fills in the pages that begin the same way.

**Agreed by the owner,** all six choices, on 31 December 2026.

**Built,** 31 December 2026, with ADR-192 accepted. On the same two apps `sv weaken` could try 56 pages where it was 20, and got an answer for 50 where it was 19; none was wrong. How it does on apps it was not designed on is an item of its own.
