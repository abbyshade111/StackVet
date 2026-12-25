# A check that cannot read what it needs sometimes says nothing

**Status:** done, 2026-12-25

**Found,** by reading, in the deep review the owner asked for on 23 December 2026 (pass 2, item 11). The owner's word
was to fix what the review found in its order; this one is filed, not built, because only the clearest case was fixed
(backlog 0914); the rest wants a sweep that reads each one.

**What happens.** Where a check reads a file with `.ok()?` and the read fails, the check ends with no finding and no
line saying it was not assessed. The email sign-in check did this for a manifest under its older name until backlog
0868. Something not assessed must never look like a pass.

**What to do.** Go through each `.ok()?` and `unwrap_or_default()` on a read in `crates/sv-check/src/`, and for each
decide: a file that may rightly be absent stays quiet, and one that is there and cannot be read adds a not-assessed
line with why.

**Built,** 25 December 2026 (ADR-167).

Every place in `crates/sv-check/src/` where a failed read was passed over was read: 57 of them in 36 files. Most were
already safe, because the failure makes the check say more (a finding kept, a credit not given), or because another
part of the report names the same file. Seven were not, and are fixed:

- **A `.gitignore` that is there and cannot be read** (a link, a folder, UTF-16 as PowerShell writes it, over the size
  limit) was reported as "this app has no .gitignore", a finding that says something untrue. It is now not assessed,
  with why.
- **A Supabase migration or a Firebase rules file over 2 MB** was passed over. A table protected in a large migration
  was reported as open to everyone, and a table created in one was not seen. The file is now named under the check
  that reads it, and no table is called unprotected while a migration is unread.
- **A sign-in server's settings** (django-oauth-toolkit, node-oidc-provider): with a settings file not read, the check
  credited the library's default code lifetime and reported refresh tokens as never expiring, both from "nobody wrote
  the setting". Neither is concluded now, and the file is named.
- **Retired grants:** with a sign-in server library in use and a fixture or settings file not read, the check said
  nothing in the app's files switches one on. It now says which file it could not read.
- **A TURN relay:** with one settings or compose file not read, the relays that were read were credited as if they
  were all of them. Nothing is credited now, and what the read files show is still reported.
- **A start script:** `npm start` in a Dockerfile or a Procfile, with a package.json that is there and is not JSON or
  cannot be read, read as a command that starts no development server, and the check passed. It is now not assessed.
- **A secret under a public name** (`NEXT_PUBLIC_`, `VITE_`, and the like) in a file over 2 MB was not looked for. The
  file is now read a piece at a time, as the credential scan reads it.

Two smaller ones: a CLAUDE.md that cannot be read is said by `sv rules` (it was taken as no CLAUDE.md), and the
outbound rules are read through the bounded reader (a very large YAML file was taken into memory whole).

A check now reads a listed file through `Missed` (`crates/sv-check/src/missed.rs`), which keeps each file it could not
read with why. The 22 files that still read one directly are listed in
`crates/sv-check/src/missed_census_tests.rs`, each with the reason it is safe, and that test fails when a read is
added without one. Each fix was broken on purpose and its test went red (14 breaks).

**What was not built, and what was not looked at.**

- A file read by its name (`sv_frameworks::plain`) was read in this sweep and is not in the test's list, so a new one
  is not caught.
- A file a check could not read for want of permission was not tried: the tests ran as an administrator, who may read
  anything. The credential scan names such a file, which the report shows as a gap.
- A start script whose package.json is not beside the Dockerfile or at the top of the app still reads as no
  development server (backlog 0931).
- The other crates (`sv-cli`, `sv-run`, `cv`, `av`) were not swept: the item names `sv-check`.

