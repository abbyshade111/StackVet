# Try sv weaken's records setting on apps it was not designed on

**Status:** open

**Why.** With `records` (ADR-192), `sv weaken` got an answer for 50 of 129 sign-in checks where it was 19. That was on Healthchecks and FlaskBB, the two apps the setting was designed on, so it does not say how it does elsewhere.

**What to do.** Choose one Flask and one Django app not looked at before, by rules written down first, as in backlog 1074. Write what is expected before each run. Count the pages that begin with a record, how many get an answer, and how many answers are wrong when looked at by hand. Say how many lines of
`records` and what setup step each needed, and how much of the app had to be read to write them.

**It needs the owner's word** on each download: the app's code, and then its packages.
