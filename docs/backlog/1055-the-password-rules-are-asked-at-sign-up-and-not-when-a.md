# The password rules are asked at sign-up and not when a password is changed

**Status:** claimed by cloud session funny-thompson, 2026-12-31

**Found,** on 30 December 2026, by taking protections out of `examples/notes-with-users` one at a time (backlog 0973).

**What happens.** The checks for short and common passwords (`probe.short-password-accepted`, V6.2.1, and `probe.common-password-accepted`, V6.2.4) try them at sign-up. The example checks both again when a password is changed. With either of those second checks taken
out, the requirement was still "checked in part". That is not a false claim: the credit is in part, and its words say "at sign-up". But V6.2.4 names "account registration or password change", and an app that forgets the second place is told nothing.

**What to do.** Where a `change-password` entry is given, offer a short and a common password there too, after the change that is known to work, and make a finding when one is taken. Sign in again afterwards, so that the rest of the run is not left with an account whose password
it does not know. Then add both removals to `crates/sv-cli/tests/one_protection_out.rs`.
