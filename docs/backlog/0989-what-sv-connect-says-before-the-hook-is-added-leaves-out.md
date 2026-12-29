# What sv connect says before the hook is added leaves out what the hook has kept since 24 December

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the fourteenth weekly review of the decision records (0981), 28 December 2026.

`where_it_goes` in `crates/sv-cli/src/connect.rs` is what a person reads before adding the hook. It does not say that the
hook now keeps the permission mode of each call (0908), looks at the app's files before and after a turn and keeps the
names of those that changed (0907), or asks git which commit the folder stands at before a command that commits as well as
after (0906). `docs/INSTALL.md` covers the first two. ADR-122's entries of 24 and 25 December do not say it was left
out, or why. The hook reads a record only with the person's consent (ADR-122), and this is the text they consent on, so
it should name all three, in few words.
