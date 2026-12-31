# Sixteen code rules could stop finding anything in one of their languages without a test going red

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found** by the first run of `tools/rule_data_breaks.py` (backlog 0975, ADR-191) on 30 December 2026: 459 changes to the rule data, 454 noticed, 5 missed.

**The sixteen.** Each of these rules was taken out for one language, and the only test asked that went red was
`every_real_rule_is_taught_every_language_it_meets_here`, which asks whether the rule is there and not what it finds:

    ast.dynamic-code-execution for ruby
    ast.dynamic-code-execution for php
    ast.shell-command for ruby
    ast.shell-command for php
    ast.shell-command for java
    ast.shell-command for csharp
    ast.shell-command for kotlin
    ast.unsafe-deserialization for kotlin
    ast.database-as-superuser for go
    ast.database-as-superuser for php
    ast.database-as-superuser for ruby
    ast.database-as-superuser for java
    ast.database-as-superuser for csharp
    ast.database-as-superuser for kotlin
    ast.database-as-superuser for c
    ast.database-as-superuser for cpp

`ast.dynamic-code-execution for java` is nearly one of them: only a test of what a clean run credits went red.

**Why it matters.** A rule that is there and finds nothing reads as "looked, and found nothing". A slip in its patterns for one of these languages
would leave a fault unreported, and may credit the requirement too. It is a missing test, not a rule known to be wrong. **`sv-cli`'s tests were not
asked,** so some may be held there.

**ConfigVet's table of defaults:**

- **Django's cookie for CSRF** is a gap. Called safe where it is not, nothing went red, so a missing setting would be accepted; taken out, only a test of
  the names on the list did. `rules_tests::django_cookies_left_out_are_findings_and_set_true_is_credit_in_part` holds the session cookie, and is where to
  hold this one.
- **Four flips make no difference:** `express.env`, `docker-node.node-env`, `docker-node.user`, and `docker.user`. The rules that read them never ask
  whether the default is safe. Either they should, or a test should hold that those four say `false`, so that the table does not say one thing and the
  rule another.

**What to do.** Give each of the sixteen, and Java's, an unsafe and a safe sample in `WITNESSES` (`crates/sv-check/src/ast/tests.rs`), and the two Django cookies
the same test. Then run the script again with `--only` for each, and no list should be all that notices.
