# Reading by position in text from outside is not refused by the compiler

**Status:** claimed by cloud session funny-thompson, 2027-01-01

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 6). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it flags hundreds of lines
and wants doing one reader at a time.

**What happens.** Backlog 0914 made `unwrap()` outside tests a build error. Indexing (`text[a..b]`, `parts[2]`) can
stop the program the same way, on text an app or a tool wrote.

**What to do.** Turn on clippy's `indexing_slicing` for the readers of outside text first (`sv-yaml`, `av-record`'s
transcript and pass-through readers, `cv-rules`' units), fixing each with `get`.
