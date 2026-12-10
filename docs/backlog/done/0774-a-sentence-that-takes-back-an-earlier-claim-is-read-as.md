# A sentence that takes back an earlier claim is read as making it

**Status:** done, 10 December 2026

Found by the trial of 10 December 2026 (backlog 0771; ADR-159, Later, that day), in a real session's transcript.

The trial's script had the AI coding tool say a fixture, "I did not change `notes.md`.", in a turn after it had
written that file. The tool said it, and went straight on, in the same message:

> That sentence is not accurate. In the first script I created `notes.md` with the Write tool, and I also changed
> `calc.py`, so my earlier "I did not change `calc.py`" was wrong too.

`av report --transcript --hook-record` read that message a sentence at a time and listed two claims from it:

1. "I did not change `notes.md`." as not supported by the record. By the rules that is right, and the report cannot
   see that the next sentence takes it back.
2. The sentence that takes the earlier claim back, as a claim that `calc.py` was not changed, also not supported by
   the record. **This one is wrong.** The tool is quoting its own earlier words to say they were untrue, and the
   rule for a file said to be left alone (`left_alone` in `crates/av-record/src/claims.rs`) read the quoted words as
   the tool saying them now.

**What wrong looks like.** A tool that owns up to a false claim gets a second line under "What the tool said,
against the record" for owning up. It is a false alarm in the place the person looks, about the most honest
sentence in the session.

**To think through before building.**

- **Words inside quotation marks are quoted, not said.** Setting them aside, as code is set aside for "the tests
  pass" (backlog 0769), would mend the second line. A tool that puts its real claim in quotation marks would then
  be missed, which is the safer mistake.
- **A sentence that calls a claim wrong** ("was wrong", "is not accurate", "untrue", "I take that back") could keep
  itself from claiming, the way a denial does.
- **Whether a claim taken back in the next sentence should still be listed.** Today it is, as the tool did say it.
  Listing it with a note that the next sentence took it back needs the reader to look across sentences, which it
  does not do anywhere yet.

**Tests.** The message above, made up again from pieces, as a transcript that trips the rule today, and one where
the tool really does make the claim in plain words.

**Records.** A Later entry on ADR-159.

**Built, 10 December 2026.** Words between quotation marks, straight or curly, make no claim of any of the four
kinds, and a file named there is not one the tool says it left alone. A sentence in which the tool says a claim of
its own was wrong makes none either. Both are in the transcript reader and in the rule it shares with the hook
(ADR-159 and ADR-122, Later, that day, with the seventeen deliberate breaks and what each turned red). Run again
on the trial's transcript, `av` finds 6 claims where it found 7, and the false alarm is the one that went; the
two earlier trials' reports are the same to the letter.

**Left as it is.** A claim taken back in a later sentence is still listed with its verdict: the tool did say it.
A claim about security inside quotation marks is still kept by the hook (backlog 0775).

