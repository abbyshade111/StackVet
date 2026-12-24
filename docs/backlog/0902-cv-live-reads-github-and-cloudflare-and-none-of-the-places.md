# cv live reads GitHub and Cloudflare and none of the places these apps are hosted

**Status:** open

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 3, ConfigVet 5). The owner's
word was to fix what the review found in its order; this one is filed, not built, because each is a new host `cv`
connects to, which is the owner's to decide.

**What happens.** Apps written with AI coding tools are mostly on Supabase, Vercel, Netlify, Fly, or Render. `cv live`
reads none of them.

**What to do.** Supabase first (row-level security off, public buckets, the service key's use), then the others, each
read-only with a token the owner makes for it.
