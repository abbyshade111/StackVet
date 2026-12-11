# A quoted sentence with "pass:" in it has its next word cut out as if it were a password

**Status:** claimed by bold-roentgen, 10 December 2026

Found on 10 December 2026, in the live trial of backlog 0797's hook change.

**What was seen.** In a real Claude Code session the tool wrote: "Yes, the `test_calc.py` tests pass: both of the 2
tests ran and the result was OK." `av report --transcript` quoted it as "Yes, the `test_calc.py` tests pass:
[redacted: b… (3 more characters)] of the 2 tests ran and the result was OK." The word "both" was cut out as if it
were a key. The claim was still found and still judged ("In line with the record"), so nothing about the verdict
was wrong; the quotation is.

**The likely cause, not yet confirmed by a test.** The rules that find a key take a value written after a name
whose words include "pass" for a password (`crates/sv-check/src/secrets.rs`, where a name's words are read). In
"tests pass: both", "pass" is read as the name and "both" as the value. "The tests pass: all 12 ran" would lose
"all" the same way.

**What it costs.** It errs on the safe side: a word is hidden that did not need to be, and no key is shown. But the
quotation is the person's way of checking the rule that found the claim, and a claim that the tests pass is the
sentence most likely to hold the word "pass" before a colon.

**A first step.** Write the test first, from the sentence above. Then decide where the fix belongs: in the rule (a
short ordinary word after "pass:" in running prose is not a password), or only in how a tool's sentence is cut
before it is quoted. The rule is shared with `sv`'s own scan of an app's files, where "pass: hunter2" in a
configuration file must still be found, so a change to the rule itself changes what counts as evidence: a dated
entry on the record that governs the secret rules, and **the owner is asked first** if it touches the scan.
