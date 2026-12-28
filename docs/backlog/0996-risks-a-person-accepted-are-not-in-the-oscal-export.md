# Risks a person accepted are not in the OSCAL export

**Status:** claimed by the Claude Code session on the owner's Mac that built 0993, 28 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** `report.json` has `set_aside`, with the verdict, the reason, who, and when. The OSCAL export reads none of it
(`crates/sv-report/src/oscal.rs`). An accepted risk shows only as *not satisfied*, and a false alarm does not show at all. A pipeline that wants
either has to read `report.json` and join the two, as the owner's does.

**What to do.** Export each as an observation tied to its finding by rule and fingerprint, with the reason, who, the day, and the day it lapses. Say in
the export and in `sv review` that this is the app owner's word and not an authorizing official's acceptance: under the Risk Management Framework only
that official accepts risk for the system, so `sv` must never write a state that reads as if they had. ADR-156 left a plan of action out because `sv`
does not know who is responsible or by when, and this keeps to that.
