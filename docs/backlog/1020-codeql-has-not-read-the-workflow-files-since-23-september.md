# CodeQL has not read the workflow files since 23 September 2026

**Status:** claimed by confident-feynman, 29 December 2026

**Found,** 29 December 2026, from a warning the owner saw on GitHub's Security page. GitHub's built-in CodeQL setup last read `main` on
23 September 2026, the day `.github/workflows/codeql.yml` took its place. That workflow has run on each push since, so the code
is read; but the built-in setup read four languages, and the workflow reads three. The one left out is `actions`: GitHub's
own rules for workflow files, such as a comment's text put into a command. Nothing written says it was left out on purpose.

**What was missed:** nothing that shows today. The same version of CodeQL as CI's (2.27.7), run by hand on `main`'s workflows and
`action.yml`, found nothing with its 17 rules, and found the fault in a workflow written to have one.

**What to do.** Add `actions` to the languages in `codeql.yml`, which the owner reviews, so a session on the owner's Mac opens it.
The warning itself goes when the owner deletes the old setup's results on GitHub's CodeQL status page.
