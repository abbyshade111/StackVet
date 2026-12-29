# A storage policy that names only its bucket protects nobody's files (29 December 2026)


Supabase keeps every stored file as a row of `storage.objects`, and the policies there decide who reaches it. `for delete
using (bucket_id = 'photos')` lets anybody delete anybody's file in that bucket. `sv` took the condition for one that asks
something, since it is not `true`, and said nothing (backlog 1018).

**A condition is now read for each bucket it names.** A part that only says which bucket asks nothing of who somebody is.
Joined with a sign-in, the whole asks only for a sign-in. Joined with anything else, such as whose folder the file is in, it
is a careful one, and nothing is said. A policy that is careful with one bucket and not with another names only the other. No
rule was added: the findings are `config.supabase-policy-allows-all`, `config.supabase-policy-any-signed-in`, and
`config.supabase-policy-reads-all`, with words and advice about files.

- **Changing or deleting files** is a finding.
- **Reading them** is a finding where the bucket's name sounds private ("likely") or a migration makes it private
  ("possible"). A public bucket's files open for anybody whatever the policy says, so that is said once, of the bucket.
  For any other bucket the report says that it was not assessed.

**A policy written `as restrictive` lets nobody in.** It takes away from what the others let in. `sv` read it as one more
policy that lets people in, so `as restrictive ... using (true)` was reported for opening a table it cannot open. It is
passed over now, and a policy that it narrows is named as not assessed, because what the two leave together is not
worked out. Three of the trial's packages write such policies, one of them to close a bucket.

**Three smaller shapes, each missed before:**

- A Realtime Database rule with only a date, `now < 1767225600000`, which is that database's test mode, is read as open.
- `supabase/schemas/`, where newer projects write what their tables should be, is read where a project has no migrations.
  Where it has them, they are what runs, and they are made from those files.
- A table that is renamed keeps its row-level security and its policies, and a column renamed to `owner_id` says whose row
  it is.

**It was tried** on the 70 published packages kept from backlog 0888, with the program before and after. Four findings were new in two copies
of one app, each read beside its file and right: a policy that lets every account delete everybody's attachments, and one that
lets every account read a table whose rows a later migration gives an owner. One policy for reading a bucket called
`selva-public` is now named as not assessed. No finding went away, and nothing else changed.

Not read: a policy that says which bucket it is not about (`bucket_id <> 'private'`) and nothing more, a bucket named by its
place in a list the database keeps, and a table moved to another schema.

How it is held: `hosted_rules_storage_tests.rs`, with each way a bucket is named beside conditions that only look like it.
