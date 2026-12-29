# Signing in is not permission: database rules that let every account in (29 December 2026)

An app built with Lovable, Bolt, and the like often lets the browser talk to its database directly, and the database's rules
are its only access control. `sv` found the rules that let anybody in. It said nothing of `allow read, write: if
request.auth != null`, which lets in anybody who makes an account, and its own fix text offered that first (backlog 0888).

Four rules, each citing V8.2.2 (data reached only by who may reach that data), and each only ever finding:

- **`config.firebase-rules-any-signed-in`.** An `allow`, or a Realtime Database `.read` or `.write`, that asks only that
  somebody is signed in. A function the rules name (`isSignedIn()`) is followed to what it asks. Changing is high severity.
  Reading is medium and "likely", since some records are meant for every account. A rule for adding records alone is left
  out: it reaches nobody else's.
- **`config.supabase-policy-any-signed-in`** and **`config.supabase-policy-reads-all`.** The same for a policy, by whom it
  lets in: `auth.uid() is not null`, `auth.role() = 'authenticated'`, or `true` for the role of the signed in; and `true`
  for everybody.
- **`config.supabase-bucket-public`.** A public storage bucket, made in a migration, in `supabase/config.toml`, or in the
  app's JavaScript.

**A list meant for everybody is not a fault, and no file says which lists are.** So a policy that only lets rows be read is a
finding when the table's columns look personal ("likely") or say whose rows they are ("possible"), and a public bucket when
its name sounds private. Any other is named in the report as not assessed, for the person to check. Before this, a policy
that let everybody read was passed over without a word.

**Migrations are now read in the order they run.** One that has run is never edited: a later one drops the policy and makes it
again. Each was read on its own, so a policy an app had put right was reported for good, and following StackVet's own advice
did not clear it. The same reading finds row-level security switched off later, which was missed, and keeps two projects in
one folder apart. A policy only for `service_role`, the server's own key, which these rules never hold back, is no longer
reported.

**A fault found on the way was worse than the gap.** Comments are made blank before the rules are read, and a letter outside
the English alphabet in one (an accent, a dash, a box drawn in a comment) moved everything after it. The line numbers were
then wrong, a table that was protected could be reported as open, and often the whole configuration check stopped. The
report said that it had stopped, so nothing was passed that was not checked.

It was tried on every package of 1,452 found by searching npm for Supabase and Firebase that carries rules or migrations: 70 of
them. **The old program stopped on 10 of the 70.** The new one stops on none. Every finding of the four new rules was read
beside its file, 19 in eight projects once two copies are left out. One more was wrong, a list of shipping zones taken to be
about people for its postal code, and that is put right: a place's name alone no longer counts. The 19 each say what the
rule does. Whether that is a fault is not in the file: a list of public profiles, who is online in a chat, and one company's
customer records shared by its staff look meant. That is why reading is "likely" and not "confirmed", and why the finding
says how to answer it.

Not read: a storage policy that names only the bucket (backlog 1018, with other shapes seen in the trial), a view, a grant, a
rule set in Firebase's or Supabase's own dashboard, and whether anybody can make an account at all.

How it is held: `hosted_rules_signed_in_tests.rs` and `hosted_rules_supabase_tests.rs`, with each way a rule is written beside
careful rules that look like it, and a file made to take for ever.
