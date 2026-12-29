# sv bundle fails whole on a picture, a video, or a PDF over 32 megabytes

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026. Not reproduced by running.

Since 23 December 2026 (ADR-164, #2835) `write_bundle` in `crates/sv-cli/src/lib.rs` reads each file it packs through
`plain::read`, which refuses one over 32 megabytes (`MAX_BYTES`), and gives up on the error. `bundle::plan` takes in
pictures, sound, video, and PDFs, so an app with one 40-megabyte `.mp4` gets no bundle at all, where it had one before.
The limit was chosen as "past any manifest or lockfile". Leave such a file out and say so in the bundle's listing, or
give the bundle a limit of its own; either way, a test with a file past the limit.
