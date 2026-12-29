# What you confirmed about a file stops counting in a fresh copy of the app, though the file did not change

**Status:** claimed by user-and-rmf, 29 December 2026

**Found** on 29 December 2026, asking which of a person's signed words still count when a pipeline makes the report.

**What happens.** When a person confirms the AI coding tool's answer to a design question, and the answer names a file, the confirmation ends if the file changed after that day (`crates/sv-check/src/confirm.rs`). Changed is read
from the file's date. A fresh copy of the project gives every file the day it was copied, so in a pipeline each such confirmation stops counting the day after it was signed. Tried with `sv` 0.4.0: a folder, and a `git clone` of it whose
`app.py` was the same byte for byte. In the folder nothing was said about the file. In the clone the report said "app.py changed on 2026-12-29, after it was confirmed on 2026-12-26". It had not changed.

Two more things follow from reading the date:

- **It can be set.** A file changed after it was confirmed, with its date put back, is still taken for the file the person looked at. So is one changed later on the day it was confirmed.
- **It is never offered again.** `sv review` offers again what ended by the calendar (ADR-180). A confirmation that ended because its file changed still has a good seal, so it is passed over, and the person is not told there that it ended.

**What to do.** As ADR-187 proposes: keep a fingerprint of what the file said when it was confirmed, under the seal, and judge by that. Then offer again, in `sv review`, what a changed file ended.
