# Try sv weaken on public Flask and Django apps nobody here wrote

**Status:** open

**Why.** `sv weaken` (backlog 1056, ADR-190) was tried on two small apps written by the session that built it, and all 24 pages did what had been predicted. That shows the method works, and nothing of how often a real app's
sign-in check comes out cleanly, how often its address is put together rightly from `include(...)` and `url_prefix=`, or whether its tests run in the container at all.

**What to do.** Choose a few public Flask and Django apps with tests, and ask the owner before downloading each, with its source and size. Write down beforehand what each page is expected to do. Count how many pages are found, tried, passed over
and why, and how each ends. If most real pages are passed over or end in "could not tell", say so in ADR-190 and to the owner before Express is built.

**One thing seen already:** packages an app keeps in its own tree (`vendor/django/...`) were read as the app's own code, and one of Django's pages was listed as "not tried".
