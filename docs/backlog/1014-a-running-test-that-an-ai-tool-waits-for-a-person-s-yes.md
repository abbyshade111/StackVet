# A running test that an AI tool waits for a person's yes

**Status:** open

**Found,** building backlog 0895 on 28 December 2026.

**What happens.** `ast.ai-tool-acts-unasked` reads the code and finds a tool that does something serious with nobody
asked first (AISVS C9.2.1). It cannot show that a pause it sees works: one that is skipped, or that the model can answer
itself, looks the same in the text. An app that pauses outside its tools is said to be not assessed.

**What to do.** The running half is proposed in `docs/PARTIAL-CHECKS.md`, under C9.2.1: the owner names one tool that
does something serious and a page where its effect shows, the stand-in model asks for it, and `sv` looks whether it
happened with nobody approving. It would settle part of C9.2.1, so it needs a decision record that says what could make
an app look as if it waited (ADR-169), and only a tool that is safe to run in a test copy may be named.
