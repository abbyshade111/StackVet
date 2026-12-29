# There is no guide to running sv in a pipeline that is not GitHub's

**Status:** claimed by user-and-rmf, 29 December 2026

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** The GitHub Action is documented and other pipelines are not. The owner's pipeline (Woodpecker and Forgejo) had to work out by itself:
a home folder the image can write to, which exit codes are a result and which are a failure, keeping the output outside the checkout, asking for
`--oscal` in the same run because the seal's key goes with the container, `SV_TRUSTED_SEALS`, the advisory data, the full git history, and that a
finding that is missing was fixed only when `examined` says it was looked for.

**What to do.** One page, for any runner, with a tested script and those eight points; what to keep as evidence and for how long; and which file feeds
which step of the Risk Management Framework, with what `sv` does not do said beside it.
