# Nothing looks for a package that was made up or is known to be malicious

**Status:** partly done: a look at names one letter from a well-known package's, against a list whose source the owner is to choose

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because the first half reads data
`sv` already has and is small; the look-alike list is new data and wants its source decided.

**What happens.** An AI coding tool can name a package that does not exist, and somebody can then publish one under
that name. The advisory data the person downloads already carries records of malicious packages, and `sv` reports only
vulnerabilities from it.

**What to do.** Report a dependency that has a malicious-package record. Then a look-alike check: a name one letter
from a well-known package, against a list kept in `data/`.
