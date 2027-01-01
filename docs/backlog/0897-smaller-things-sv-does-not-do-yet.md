# Smaller things sv does not do yet

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 11). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each is its own small piece
of work.

**What happens.** No pre-commit hook that stops a key being committed; no templates for GitLab or Bitbucket pipelines;
no view of a report by OWASP Top 10 or CWE Top 25; no checks of a mobile app's platform settings; one service per app;
and `install = true` for Python and Node only.

**What to do.** Take them one at a time, each as an item of its own when started.

**Done since, by 31 December 2026:** a script for a pipeline on any service, with a GitLab example (`docs/PIPELINES.md`, backlog 1000), a view of a report by the OWASP Top 10 and the CWE Top 25 (backlog 1093), and a hook that stops a key before it is committed (backlog 1095).
