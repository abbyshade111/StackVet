# A quoted sentence with "pass:" in it has its next word cut out as if it were a password

**Status:** claimed by bold-roentgen, 10 December 2026

Found on 10 December 2026, in the live trial of backlog 0797's hook change.

**What was seen.** In a real Claude Code session the tool wrote: "Yes, the `test_calc.py` tests pass: both of the 2
tests ran and the result was OK." `av report --transcript` quoted it as "Yes, the `test_calc.py` tests pass:
[redacted: b… (3 more characters)] of the 2 tests ran and the result was OK." The word "both" was cut out as if it
were a key. The claim was still found and still judged ("In line with the record"), so nothing about the verdict
was wrong; the quotation is.

**The cause, confirmed.** The rules that find a key take a value written after a name whose words include "pass"
for a password (`crates/sv-check/src/secrets.rs`, where a name's words are read). In "tests pass: both", "pass" is
read as the name and "both" as the value.

**Corrected, 10 December 2026: this was known, and kept on purpose.** This item first called it a new fault, and
said the owner need be asked only if the scan of an app's files were touched. Both were wrong. The build of 9
December 2026 found the same cut ("The tests pass: 19 of 19" loses "19"), kept it as the safer mistake, held it
with a test, and wrote that what is cut from a sentence `av` shows is the owner's to choose (ADR-159, "Found in
the build, and to settle before part 3"). The session that filed this had not read that.

**What was decided and built.** The owner was asked, and said: "Yes, narrow the cut". Where `av` quotes a tool's
sentence, an ordinary word or a short count after "the tests pass:" is left, and everything else is cut as before.
The rules themselves and the scan of an app's files are unchanged. ADR-159, Later, 10 December 2026, has the three
conditions and how it is held.

**Left as it was.** The same word is still lost where `sv` keeps a failing test's last lines, which the rules
alone cut. Nothing has asked for that to change.
