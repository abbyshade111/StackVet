# cv and av have no page that says what they trust and what they do not

**Status:** done, 29 December 2026

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, process 9). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a document the owner
should read before it is published.

**What happens.** `sv` has "The fence" in `docs/ARCHITECTURE.md`. `cv` reads an account with a token and runs outside
tools; `av` reads a record the watched tool can write to. Neither has a page that says who can change what each reads,
and what a report can and cannot show because of it.

**What to do.** A short page for each: what it reads, who else can write there, what it runs, what it connects to, and
what follows for a reader of its report.

**Done.** `docs/CONFIGVET-TRUST.md` and `docs/AGENTVET-TRUST.md`, listed in `docs/README.md`. The claims were checked against the code, and those that could be tried were: which programs each starts, both with the network cut off, and which comments
quiet which tool. The last found that a comment hides Trivy's findings with nothing said (backlog 1034). `docs/AGENTVET.md` said every record is chained, which is true of three of the five; that is mended.
