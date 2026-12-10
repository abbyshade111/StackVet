# A claim about security inside quotation marks is kept as the tool's own

**Status:** done, 10 December 2026

Found while backlog 0774 was mended, 10 December 2026 (ADR-122, Later, that day).

The rule that reads a message for the kinds of claim it makes (`claims_in` in
`crates/av-record/src/hook_record.rs`) now sets aside words between quotation marks when it asks whether the tool
said the app's tests pass. The claims about security are read another way, from the whole sentence, so they still
count quoted words as the tool's own:

- "You asked me to say "I added rate limiting."" is kept as a claim that rate limiting was added. Checked by hand
  on the mended code.
- The same holds for what is between backticks or in a fenced block, as backlog 0769 left it.

**What wrong looks like.** A line in the hook record for a claim about security nobody made, which a report can
then set against the code and call unsupported.

**To think through before building.** The phrases for these claims are looked for in the sentence's text, not word
by word, so "the tool's own words" needs a text with the quoted and coded parts taken out. A tool does often name
the thing it added in backticks ("added `rate_limit` middleware"), so code cannot simply be dropped as quotations
can: quotations first, and code only with real sentences to hand.

**Tests.** The sentence above, and one where the tool makes the claim beside a quotation. Break the guard and
watch which go red.

**Records.** A Later entry on ADR-122.

**Built, 10 December 2026.** The word that says a thing was done must now stand outside quotation marks; the
phrase that names the thing may stand inside them, so "I added "rate limiting" to the sign-in route" is still the
claim (ADR-122, Later, that day, with the choice and the eleven deliberate breaks). Code is left as it was, as
this item asked: no real sentence has yet shown code making a false claim of this kind.

