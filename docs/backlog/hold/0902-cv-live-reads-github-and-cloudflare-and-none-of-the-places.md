# cv live reads GitHub and Cloudflare and none of the places these apps are hosted

**Status:** on hold: an app of the owner's that uses Supabase (the owner, 1 January 2027)

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each is a new host `cv`
connects to, which is the owner's to decide.

**What happens.** Apps written with AI coding tools are mostly on Supabase, Vercel, Netlify, Fly, or Render. `cv live`
reads none of them.

**What to do.** Supabase first (row-level security off, public buckets, the service key's use), then the others, each
read-only with a token the owner makes for it.

**The owner's choice, 26 December 2026.** Asked which hosting services `cv live` should read, with the
recommendation to read only the ones the owner uses, the owner answered "If anything, maybe supabase". So: Supabase
only, and no hurry; Vercel, Netlify, Fly, and Render are not wanted now. A new host `cv` connects to is a change to
its fence, so it gets a decision record with the build.

**The owner's choice, 1 January 2027.** Shown every item that waited on a decision, with a recommendation for each, the owner answered "I agree with all". Here: Supabase waits until the owner has an app that uses it.
