# Nothing checks that a risky action by an AI needs a person's yes

**Status:** claimed by cloud session funny-thompson, 2026-12-28

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 9). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a new family of checks
for AISVS C9.2 and wants a design entry first.

**What happens.** Nine of the ten requirements under AISVS C9.2 are untouched. An app whose model can send mail, spend
money, or delete records without anyone confirming draws nothing.

**What to do.** Read the tools the app gives its model, find the ones that change something outside, and report those
with no confirmation step in the code path.
