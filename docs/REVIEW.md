# Recording your own word: `sv review` and its seals

This is the one full account of `sv review`: what it records, how its seal is made and checked, and how to set it up
on this computer, in the container, and in CI. The README and the guide each say it in a few lines and link here.

## Why the step exists

Your AI coding tool writes most of what goes into `stackvet.toml` and `security-notes.md`, and it rewrites code until
a warning stops. Writing `by = "owner"` into the file is the easiest way to stop one. So an entry counts as yours only
once **you** record it with `sv review`, which runs only in a terminal someone is typing in, something an AI coding
tool does not have. Until then it counts as the tool's word, a step lower, and the report says so. A line saying
`owner` that was never recorded this way still counts as the tool's word, because a tool trying to quiet a warning
could write that line too.

## What it records

- **A finding set aside** under `[[finding-review]]` in `stackvet.toml`, with a reason: a false alarm, or a risk you
  choose to live with for now. A real finding is fixed in the code and checked again; recording it does not make it
  go away.
- **An answer of the tool's that you looked at yourself and confirm.** The report then shows it as the tool's words a
  person confirmed, never as your own.
- **Your own answers:** a `[design]` answer or a `[checked-by-hand]` result written with `by = "owner"`, and a section
  of `security-notes.md` marked `Written by: owner`. A section your AI coding tool wrote down from what you told it
  is offered too: type `mine` and `sv review` marks it `Written by: owner` and records it as yours, so you need not
  change the file yourself.
- **The two answers that set the app's level,** who uses the app (`[app] audience`) and what it holds about people
  (`[data] categories`). Your AI coding tool usually writes both. Once you confirm them, the report says the level
  rests on answers you confirmed, and when; change either later and they are unconfirmed again until you run
  `sv review` once more. Confirming them never changes the level: it says whose word the level rests on.
- **The pages meant for everybody,** which `public` under `[stack.run.users]` in `stackvet.toml` lists, such as a price
  list. Your AI coding tool usually writes this too, and it may have left the sign-in check off a page by mistake, so for
  each page `sv review` shows which part of the code serves it, and any check written there on who may use it. Open each
  in a private browser window before you confirm. A page added to the list later is asked about again, and a page you
  confirmed counts only in a run that showed it to somebody not signed in.
- **A check only you can make,** such as whether the live site's certificate is the right one. `sv review` lists the
  ones with none recorded; type the id of one, and it shows the requirement and how to make the check, asks what the
  check showed, and asks you to type what you did and what you saw. It never writes that sentence for you.
- **A thing done on the checklist before going live.** Ticking a line is a note that you did it, and nothing more: it
  counts toward no requirement. Questions on the checklist are answered in `stackvet.toml`, and something the report
  found is settled by the next report, so neither is offered to tick.

Your AI coding tool may write entries too, as proposals (`by = "ai-tool"`), and the report lists them, but a proposal
counts for nothing.

## What each question tells you first

A signature shows who signed, and cannot show that they knew what they signed. So before each question `sv review`
says four things: **what you are saying**, **what you are not saying**, **what it changes** in the report and for a
program that reads it, and **how long it lasts**. An accepted risk, for example, stays on the list of findings, still
fails a build set to stop on findings, and lapses after 90 days.

`I do not know` is always an answer. It records nothing, and `sv review` then says how to find out. Pressing Enter
records nothing either.

**To fix a typo, or put it in your own words, type `edit` before you sign.** The words there now are on the line: the
arrow keys move in them, Backspace deletes, and Enter keeps the line as it is shown. You then see it again before you
sign. This works for a finding's reason, for what you looked at, for a check made by hand, and for an answer in
`security-notes.md`. If you sign with your name rather than `owner`, you see the name as you typed it first.

## What it will ask, what you signed, and how to take it back

`sv review` starts by counting what there is to go through. It also says what it will **not** ask about: findings that
have no `[[finding-review]]` entry yet, and anything the last report did not look for.

It ends with a numbered list of everything you signed just now. Type a number, then:

- `edit` to change the words and sign it again. If you do not sign it again, it stays as you signed it.
- `back` to take it back. The file is then as it was before you started.

`all` takes back every one, after you type `yes`. Enter keeps them.

**To change something you signed another day,** run `sv review --signed`. It lists what you have signed that counts on
this computer. `sv` cannot know what such an entry was before, so taking it back leaves what claims least: a check by
hand, a tick, or a confirmation is removed, and a finding or an answer stays as a proposal with no signature. It says
which before it asks.

Taking something back changes your files and the next report. It does not reach a report or an export you have already
handed on: send a new one.

**If you ticked the checklist before 28 December 2026,** some of those ticks were recorded as checks made by hand of a
whole requirement, in words `sv` wrote. They no longer count, whoever signed them. The report lists them, and
`sv review` offers each check itself in its place.

## When what you signed stops counting

Three things you sign stop counting 90 days later, so that somebody looks again:

- a risk you accepted, and a false alarm that is not about a line of code, such as one about a package or a setting;
- a check you made by hand;
- your confirmation of something your AI coding tool answered or checked. If you confirmed a check the tool made, it ends
  when that check does, if that is sooner.

After that day, a false alarm is a finding again and can stop a build set to stop on findings. An accepted risk is no longer
shown as accepted. A check or a confirmation no longer counts for its requirement.

**You are told 30 days before.** The report lists each one that is about to end, with its last day, and `sv review` says
the same when it starts. It then shows you each again in full, one at a time. Sign it only if you have looked again and it
still holds: it then counts for another 90 days. Press Enter, and it keeps the day it had. A check by hand is not signed
again: `sv review` shows how to make it, and asks what you saw this time.

`sv review` also offers the ones that have already ended.

**For a pipeline,** `lapses` in `report.json` lists everything signed that has a last day (`until`), and `soon` is true for
one with 30 days or fewer left. Being about to end is not a finding, and does not change how `sv` exits. To see them:

```bash
jq '.lapses[] | select(.soon)' report.json
```

A false alarm about a line of code ends when that line changes, which no date can say. An answer to a design question, and a
section of `security-notes.md`, have no last day.

**A confirmation also ends when the file it is about changes.** If your AI coding tool's answer names a file, what you confirmed is that file as you saw it. `sv review` keeps a fingerprint of what the file said, under your signature, so the
confirmation counts wherever the report is made, a fresh copy in a pipeline included, until the file says something else. Then `sv review` shows it to you again. One you signed before 29 December 2026 has no fingerprint, and is judged by the
file's date, which is new in every fresh copy. `sv review` offers those again too, so that you can look and sign them anew.

## How it goes

```text
 AI coding tool             you, at a terminal         sv review                    wherever the report is made
 ──────────────             ──────────────────         ─────────                    ───────────────────────────
 writes an entry as a
 proposal (by = "ai-tool",
 or "Written by: AI
 coding tool")
        │
        └──────────────────► run `sv review ./my-app`
                                      │
                                      └──────────────► shows each entry not yet
                                                       yours (the finding's line
                                                       of code, never a line that
                                                       may hold a key), asks your
                                                       name or `owner`
                                                              │
                                                       signs it with the key in
                                                       ~/.config/stackvet/
                                                       (review-signing-key), and
                                                       puts the key's public half,
                                                       with the app, on the list
                                                       ~/.config/stackvet/allowed_signers
                                                              │
                                                              └──────────────────► checks each signature against
                                                                                   the list: on this computer,
                                                                                   in the container (the list
                                                                                   mounted read-only), or in CI
                                                                                   (SV_TRUSTED_SEALS); a good one
                                                                                   counts as yours

 Side notes: a passphrase on the key means nothing can sign as you without it, your AI coding tool included.
 The seal cannot show who was at the keyboard (without a passphrase), or that a trusted key is yours.
```

What you record is written back into `stackvet.toml`, or into `security-notes.md` for an answer there, with the date and a
*seal*. The seal covers the date, so changing it by hand undoes the signature.

Before 28 December 2026, `sv review` recorded no date for a `[design]` answer or a section of `security-notes.md`. Those you
signed then still count, and the report says the day was not recorded. To give one a date, run `sv review --signed`, take it
back, then run `sv review` and sign it again.

When you confirm a section of `security-notes.md` that your AI coding tool wrote, the name you type is written there too,
beside the date and under the seal. The file is part of your app's folder, so anyone who can read the app's code can read the
name. Sections confirmed before 28 December 2026 say the name was not recorded.

If a section is changed after someone confirmed it, or its date or name is, it counts as your AI coding tool's word again, and
the report says that its seal does not count and why. `sv` cannot tell when somebody deletes the seal's line altogether: the
file's history in git shows that.

An `sv` from before that date cannot read the new ones: it stops at the date in `stackvet.toml`, and treats a dated answer in
`security-notes.md` as not signed. If your pipeline uses a fixed version of `sv`, update it before you sign new answers.

## The key, and its passphrase

`sv review` signs with a key of its own, kept in your own settings folder (`~/.config/stackvet/review-signing-key`),
outside the app. The first time, it makes the key and asks whether to protect it with a passphrase: yes or no, and
Enter means yes. A passphrase can be anything but `none`, `no`, or nothing: typed where the passphrase goes, those
are taken as a wish for none, and asked about. If `sv review` refuses the passphrase you type, it says what to try,
and how to make a new key without losing what you recorded with the old one. With one, nothing can sign as you
without it, your AI coding tool included, since the passphrase is only in your head; you type it each time you run
`sv review`. Without one, every entry the key signed says so in the report, on the computer that holds the key.

## The list of trusted keys

A signature is checked with the key's *public half*, which can check a signature but never make one. `sv review` puts
that public half, with the app it may sign for, on a list of trusted keys beside the key
(`~/.config/stackvet/allowed_signers`), and shows you one line to give any other computer that should count what you
record: CI, the container, or a second computer of yours. The line is not a secret: anyone can read it, and nobody can
sign with it.

Wherever the report is made, it checks each signature against the list. An entry that was changed afterwards, never
signed, or signed with a key the list does not name, is a proposal again, and the report names the key it trusted and
where the list came from, so you can tell it is yours. A signature also names the app, so an entry copied into another
app is a proposal there. On your own computer that means the app's folder: an app moved to another folder is a
proposal until you run `sv review` in it. On a computer with no list at all the signature cannot be checked, so the
entry does not count, and the report says how to make it count.

## What it cannot show

Who was at the keyboard, unless your key has a passphrase; and that a trusted key is yours, since whoever can change the
list, or the repository variable, can add one. A tool set on faking it, running as you, could do either; it stops the
easy way, not every way. Keep the key file private.

## Setting it up where the report is made

**On this computer**, with `sv` installed, nothing more: `sv review ./my-app`, and the reports made here read the list
beside the key.

**With only Docker**, once, make the folder the key is kept in, so that it is yours and only yours, with the list in it
(made now, because a file that is not there when a container starts is made as a folder in its place, and `sv review`
can no longer add to it):

```bash
mkdir -p ~/.config/stackvet && chmod 700 ~/.config/stackvet && touch ~/.config/stackvet/allowed_signers
```

Then, each time, in a terminal in the app's folder (on Linux, add `--user "$(id -u):$(id -g)"` after `docker run`):

```bash
docker run --rm -it --network none -v "$PWD":"$PWD" -w "$PWD" -v "$HOME/.config/stackvet":/sv-config/stackvet -e XDG_CONFIG_HOME=/sv-config ghcr.io/abbyshade111/stackvet-sv review .
```

`-it` gives it your terminal to ask its questions in, and the second `-v` lets it keep its key in that folder on your
computer rather than inside the container, which is thrown away when it ends.

**The container that writes your reports** needs only the list, and never the key beside it: pass
`-e SV_TRUSTED_SEALS="$(cat ~/.config/stackvet/allowed_signers)"`, or mount the list alone, read-only, with
`-v "$HOME/.config/stackvet/allowed_signers":/sv-config/stackvet/allowed_signers:ro -e XDG_CONFIG_HOME=/sv-config`.
For the container your AI coding tool starts, the guide (`docs/GETTING-STARTED.md`, step 5) gives the whole
`.mcp.json` with that mount. `sv review` adds to the same file, so the container sees each app you add without a
change there.

**CI**: give it the one line `sv review` showed you as the variable `SV_TRUSTED_SEALS`. On GitHub: the repository's
Settings, then Secrets and variables, then Actions, then Variables, and pass
`SV_TRUSTED_SEALS: ${{ vars.SV_TRUSTED_SEALS }}` to the step that runs `sv`.

Entries recorded before 6 October 2026 were sealed another way; the README's last section says what to do with them.
