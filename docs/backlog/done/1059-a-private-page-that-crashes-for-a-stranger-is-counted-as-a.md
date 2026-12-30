# A private page that crashes for a stranger is counted as a refusal the app logged

**Status:** done, 30 December 2026

**Found,** on 30 December 2026, while building backlog 1054.

**What happens.** For V16.3.2, `plant_log_markers` (`crates/sv-check/src/signed_in/signin.rs`) asks for each private page as somebody not signed in, and takes any status of 300 or more as the app refusing. A 500 is one. Shown against the stand-in app, with `/account`
answering 500 to a stranger and its log saying so: the requirement was credited in part, and the report's words were "which the app refused with 500". A 429 is taken the same way, though a limiter that keeps answering voids every credit made before the log is read.

**Why it is wrong.** ADR-021: a crash's or a rate limiter's answer is never read as the app refusing. `RESTS_ON_A_REFUSAL` withholds the credits it lists after a crash, and this one is not listed: the log is read afterwards, from the markers.

**What to do.** Count only an answer from 300 to 499 that is not a 429, as `crates/sv-check/src/signed_in/user_refusals.rs` does for the signed-in user, with one function for both. Test it with a page that crashes for a stranger and a log that records the 500. Look at whether the
other log checks take a status the same way: the refused bypass attempt (V16.3.3) counts any status of 300 or more too.

**Not known.** Whether any real app's report has rested on this. It needs a private page that crashes for a stranger and opens for a user.

**Built,** 30 December 2026 (ADR-021, Later). The refused bypass attempt had the same fault, shown by a test, and is mended with it. All three questions whose refusals are looked for in the log now ask the one rule, `answer_of`.
