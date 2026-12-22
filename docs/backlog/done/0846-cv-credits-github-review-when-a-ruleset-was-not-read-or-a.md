# cv credits GitHub review when a ruleset was not read or a rule needs no approvals

**Status:** done, 22 December 2026

Found 22 December 2026 by the review of StackVet, ConfigVet and AgentVet at the owner's word, checked against `main` at `7fb6aee`; the owner asked for this and the four items beside it (0845 to 0849) to be fixed.

**What happens.** `cv live github` credits "no one may bypass review" when a ruleset's details could not be read, or
when there are more rulesets than it reads: the unread ones are noted but left out of the bypass check
(`crates/cv-live/src/judge.rs`). It also never reads how many approvals a review rule needs
(`crates/cv-live/src/github.rs`), so a rule that needs none, which lets an agent merge its own change, is credited.

**What to do.** A ruleset not read makes the bypass question not assessed, never a pass; a review rule that needs no
approval is not credited as review.

**Built, 22 December 2026.** A ruleset not read leaves the bypass question not assessed, and the approvals a review
asks for are read from the branch's rules and classic protection: none is a finding, none but the code owners' is not
assessed (ADR-157, Later, 22 December 2026). Tests: `crates/cv-live/src/judge_review_tests.rs`.
