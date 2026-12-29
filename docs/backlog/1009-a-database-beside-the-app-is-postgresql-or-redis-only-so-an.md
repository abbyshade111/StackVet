# A database beside the app is PostgreSQL or Redis only, so an app on MySQL, MongoDB, or pgvector still cannot be started

**Status:** partly done: pgvector, whose image is not one of Docker's own official ones: whom to trust for it is the owner's choice.

**Found,** by cloud session funny-thompson, building 0889, 28 December 2026.

**What happens.** `services` under `[stack.run]` starts PostgreSQL or Redis (ADR-177). An app that needs MySQL, MariaDB, or MongoDB,
or an extension the official PostgreSQL image does not carry, such as pgvector, still stops as it starts, and everything about
the running app is *not assessed*.

**What could be done.** Each is one more pinned image in `crates/sv-run/images/Dockerfile` and one more row in
`crates/sv-run/src/services.rs`: its user, the places it writes, its question, and the names the app is told. **The cost:** each
is one more image every run of the checks fetches, and one more for Dependabot to move, so add one when an app needs it rather
than all at once. pgvector's image is not one of Docker's own official ones, so it is also a choice of whom to trust, which is
the owner's.
