# sv review asks for a signature without saying what is being signed

**Status:** done, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** Each prompt shows less than `sv` knows about the thing being signed (`crates/sv-cli/src/review.rs`):

- **A finding set aside** (`record_finding`) shows the rule id, the file, the line, and the proposed reason. It leaves out the finding's title,
  severity, what could happen, and the requirements it is about. For a known vulnerability there is no line, so the person sees "No line of the file
  has this fingerprint" and an id. It does not say that an accepted risk lapses after 90 days (`CURRENT_FOR_DAYS`), or that the reason, often the
  AI coding tool's, is signed as theirs word for word.
- **A check by hand** (`Asked::about`) shows its title, and leaves out the instructions in `data/human-checks.json`: what to do, and what counts as
  the wrong answer.
- **A design answer** shows the question, and leaves out `howToFindOut` in `data/design-questions.json`.
- **None of them** says what the report will then say, how long the answer lasts, or that a pipeline may act on it. In the owner's pipeline an
  accepted risk becomes a plan-of-action item marked `deviation-approved`, with no deadline.

**What to do.** Before each prompt, the same four short lines: *You are saying*, *You are not saying*, *What it changes*, and *How long it lasts*,
built from the data files `sv` already has. The answer "I do not know" is offered by name, records nothing, and says how to find out.

**Order,** build after 0991, whose record (ADR-174) decides the wording of the prompts.

**Added** 28 December 2026, at the owner's word while this was being built: "The edit function in sv review is very
clunky - I couldn't go back and fix typos in several cases." `edit` took a whole new line typed from nothing, was not
offered at an answer in `security-notes.md` or a check by hand, and an arrow key put `^[[D` in the words.

**Built** 28 December 2026 with 0991 (ADR-174, "As built"). An entry already signed still cannot be changed from
`sv review`; that is 0993.
