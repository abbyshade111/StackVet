# A storage policy that names only the bucket lets anybody reach everybody's files

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found,** in the trial for backlog 0888 on 29 December 2026, on 70 published packages that carry Supabase migrations or
Firebase rules.

**What happens.** Supabase keeps files as rows of `storage.objects`, and its policies are written there. `create policy "..." on
storage.objects for delete using (bucket_id = 'photos')` lets anybody delete anybody's file in that bucket. `sv` reads the
condition as one that asks for something, since it is not `true`, and says nothing. The trial's migrations hold about a
dozen of these.

**What to do.** Read a condition that names only the bucket, alone or with a sign-in, as one that asks nothing more. For
changing and deleting it is a finding; for reading, only where the bucket is private or sounds so.

**Smaller shapes seen on the way,** each missed today: a Realtime Database rule with only a date (`now < 1767225600000`), which is
that database's test mode; Supabase's `supabase/schemas/` folder, where newer projects write their tables; and a table that
is renamed, whose policies `sv` then keeps under the old name.
