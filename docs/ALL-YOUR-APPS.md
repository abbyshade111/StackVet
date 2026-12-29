# All your apps on one page, and what changed between checks

For the day you have more than one app, or want to see how one changes: the dashboard, the history it keeps if you
turn it on, and `sv compare`. Each reads reports StackVet already wrote and checks nothing itself. The guide
([`GETTING-STARTED.md`](GETTING-STARTED.md)) says how to get the first report.

Once each app has a report, `sv dashboard` puts them on one page you open in a browser: every app in alphabetical
order, each with its own view of what was found, what was not examined, and where its requirements went. When its AI
coding tool asked `sv` to check it while building it, the view also says what the tool was given and, between its first
check and its last, how many findings went, were set aside, and were new. It reads
the reports already there and checks nothing itself, so run `sv report` on an app first to bring its part up to
date. Give it the app folders, and the file to write:

```bash
sv dashboard ~/code/app-one ~/code/app-two --out ~/sv-dashboard.html
```

It writes only that file, never inside an app's folder, and never over a file it did not make.

To see how each app changes from one check to the next, turn on history once: `sv history on`. From then on, each
`sv report` you run keeps a small record of the run in your home folder, readable only by you and never your code, and
`sv dashboard --out ~/sv-dashboard.html` shows every app you have checked, each with its runs over time. A run is only
compared with an earlier one of the same kind, so a quick check after a full one does not make the app look worse.
`sv history off` stops it, and `sv history forget --all` deletes what was kept.

To see what changed between two particular reports, history on or not, keep a copy of the older report folder and run
`sv compare`:

```bash
cp -R stackvet-report ~/report-before   # before the change
sv report .                             # after it
sv compare ~/report-before              # the newer is this folder's report
```

It lists each requirement whose status moved, with what it gained or lost (a check that now credits it, a finding
that went away), the findings that came or went, and the counts. It writes nothing. It says first when it cannot show
that a report is one StackVet wrote on this computer, or when the two runs were not alike (a different kind of run,
level, `stackvet.toml`, security notes, or version of StackVet), since a requirement can then move for that reason
alone.

### For a program: when to look at the security plan again

A system security plan describes an app as it was when the plan was written. A new way to sign in, a new kind of data, or a new outside service can make part of it out of date. `sv compare --json` prints the
same comparison for a program, so a pipeline can open a review of the plan when one of those changes:

```bash
sv compare ~/report-before stackvet-report --json > what-changed.json
```

| Field | What it holds |
|---|---|
| `what_the_app_is` | The answers in `stackvet.toml` that changed, with what the code shows; and the kinds of data and the outside services that are `new` or `gone`, by name |
| `requirements` | Each requirement that `began-to-apply`, `stopped-applying`, or `moved`, with its status in each report and what it gained or lost |
| `read_again` | The NIST SP 800-53 controls those requirements relate to, each with the requirements that are why |
| `findings` | The findings that are `new` or `gone`. One that is gone was fixed only if its `looked_for` is `ran` |
| `cautions`, `alike` | What could make the comparison mislead. `alike` is false whenever `stackvet.toml` changed, which is the usual case here |
| `not_known` | What could not be compared, and why |

A control under `read_again` is one to read the plan's part on again. It is never said to be met or unmet, and StackVet does not say a change is significant: a person decides that. A field that is `null` is not
known, and an empty list means nothing changed. The kinds of data and the outside services are compared only between reports written by a StackVet that keeps them (since 29 December 2026).

The controls come from StackVet's own reading of ASVS against the NIST catalog. It covers ASVS alone, so a requirement about AI has none, and `not_known` says how many there are.
