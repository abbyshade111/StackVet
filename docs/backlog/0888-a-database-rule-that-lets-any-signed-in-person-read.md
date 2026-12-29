# A database rule that lets any signed-in person read everything draws nothing

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, StackVet 2). The owner's
word was to fix what the review found in its order; this one is filed, not built, because it is a new rule, which
wants its requirement read and cited with care.

**What happens.** A Firebase rule of `allow read, write: if request.auth != null` passes without a word, and the fix
text for an open rule offers it first. Supabase policies of `using (true)` and public storage buckets are not read.

**What to do.** A finding for each, saying that signing in is not the same as being allowed, and fix text that shows a
rule tied to the record's owner. Small.
