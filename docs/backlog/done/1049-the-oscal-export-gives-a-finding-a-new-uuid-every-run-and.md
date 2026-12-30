# The OSCAL export gives a finding a new uuid every run, and names what is behind it by codes alone, in an order that moves

**Status:** done, 30 December 2026

Filed 30 December 2026 at the owner's word, from a report by the cato-pipeline session, which keeps `sv`'s OSCAL export each week. The owner signs a
disposition for each finding that is not satisfied, and a disposition names its finding by uuid. The record is on ADR-156 (Later, 30 December
2026).

**Built** 30 December 2026, all of it; ADR-156 (Later, 30 December 2026) says how, and what it cannot do. The text below is as it was filed.

**What was seen.** Over four weekly runs the same two findings had a different uuid each time, and so had their observations and the actor in `origins`,
so signed dispositions named findings no longer there. The session also reported that an observation gives only a count of what was found.

**What the code does.**
- Every uuid is made from the SHA-256 of `report.json` and a name (`uuid` in `crates/sv-report/src/oscal.rs`). The report differs on every run, so every
  uuid does.
- The findings are named already, since backlog 0754 (in v0.4.0): `finding-rule` and `finding-fingerprint` properties on the observation. The sentence in
  its description gives only the count, and the report from cato did not mention the properties.
- Those pairs follow the report's order, by severity, file, and line, so moved code can reorder them and renumber their groups.
- A set-aside finding's uuid is made from its place in the list (`observation/set-aside/{i}` in `crates/sv-report/src/oscal/word.rs`).

**To do, in one pull request.** Lasting uuids without the rest would let a disposition matched by uuid alone carry over to different flaws under the same
requirement.
- Make the uuid of a finding, observation, actor, component, party, and resource from the tool, the app's name, and what the item is about. Keep the
  result's and the document's made from the report's SHA-256.
- Make a set-aside observation's uuid from its verdict, rule, and fingerprint, and see that two entries alike in all three still get one each.
- Write the pairs in order of rule and fingerprint.
- Add a `finding-title` property to each group, for `sv`'s rows and `cv`'s, passed through `plain` as other people's words are.
- List each rule and fingerprint in words, in that order, in the description of the observation and of the finding: the owner's signing tool covers
  descriptions and reads no properties, and a signature by uuid covers only the finding's own (added 30 December 2026, from the cato-pipeline session).
- Say in the document that a finding's uuid names the requirement and not what was found, and that the pairs say that.

**Tests, each to be broken on purpose:**
- Two reports of one app that differ only in their run have the same finding, observation, and actor uuids, and different result and document ones.
- Another app's name, or `cv` in place of `sv`, gives different uuids, and no uuid is used twice in one document.
- One finding exchanged for another, with the count the same, keeps the finding's uuid and changes the pairs and both descriptions.
- The same findings in another order give the same properties.
- NIST's schema accepts every document.

**For whoever reads the export.** Have a signature cover the descriptions, or the pairs compared as a set without `group`, and not the title. When this
lands, uuids change once more and then last, so dispositions that name one are signed once more.
