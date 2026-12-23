# Headers, host names, links, and an app's text read more loosely than a browser, curl, or the disk reads them

**Status:** done, 23 December 2026

**Found,** in the deep review the owner asked for on 23 December 2026 (its items S12, S15, S16, S17, S20, S21, S23,
and S24; S16 and S17 tried in part there, the rest by reading), and built at their word ("start fixing those, then
move to fixing all the other things in the report, in order of priority").

**What happened, and what was built,** 23 December 2026.

- **A stored page's headers (S15).** A member's saved page earned the V3.2.1 credit, and its high finding was hidden,
  when its `Content-Security-Policy` held the word "sandbox" anywhere or its `Content-Disposition` held "attachment"
  anywhere: `sandbox allow-scripts allow-same-origin`, which lets the page's script take the sandbox off, `report-uri
  /csp/sandbox`, and `inline; filename="attachment.html"` all passed. The headers are now read by their own words
  (`crates/sv-check/src/signed_in/saved_page.rs`), and the finding says when a sandbox allows both.

- **The first look's cookie check (S21).** "httponly" or "samesite" anywhere in a `Set-Cookie` header was enough, so
  `theme=httponly-samesite` passed as a cookie with both. The check now uses the one reading of a cookie the signed-in
  checks use, which also drops the spaces around an attribute's name as a browser does.

- **`sv probe`'s host name (S17).** Curl is held to the addresses `sv` checked by the name as typed. `x%2ey.example`
  (which curl reads as `x.y.example`), a name with a leading hyphen, and an address written short or in hex (`10.1`,
  `0x7f.0.0.1`, which curl reads as addresses) were taken. A host name is now letters, digits, hyphens, underscores,
  and dots, with no part empty or beginning or ending with a hyphen and no last part that is a number, and a port is a
  number from 1 to 65535.

- **Links under `stackvet-fetched` (S16).** `sv report <address>` made the folders for a fetched project all at once,
  following a link already there by any of those names; the project was then unpacked where the link pointed and, no
  longer under a folder of that name, read as the person's own app, which `sv` starts. Each level is now made, or
  found, as a real folder, and a link is refused before anything is downloaded. The record beside the project is
  written as a new file, never through a link that leads nowhere.

- **The download's size (S23).** Curl's `--max-filesize` stops a download whose size is not said beforehand only from
  curl 8.4 on, and the hosts send archives that way. `sv` now counts what has arrived and stops curl itself. An
  archive's entry is written as it is read, where it was held whole in memory first.

- **The report folder's lock file (S20).** `sv` empties its lock file and writes it again in place, so a hard link by
  that name in a report folder, to a file of the owner's, had that file emptied. The lock and the holder file are now
  opened without following a link and refused when the file opened has a second name.

- **`av report --out` (S24).** The folder was readable by everybody on the computer, while the records it sums up are
  the owner's alone. The folder is now 0700 and each file 0600 from the moment it is made, a folder from an earlier
  run included.

- **An app's text as a heading (S12).** Text of several lines (a finding's words, an answer, a run's note) could hold
  a line `## Nothing was found`. A renderer shows it as a section of the report's own, and the short pages, cut from
  the report by its `## ` lines, took it as one. `markdown::inert` now escapes a `#` that begins a line and a line of
  only `=` or `-`.

**How it was checked.** Each guard was broken on purpose and its tests read, then put back: the two header readings, 3
tests fail; the host name and port, 3; the links and the record, 2; the two size limits, 3; the hard link, 1; the
private folder, 2; the heading escape, 4.

**What is not done.** The short pages are still cut from rendered text (backlog 0864). `sv probe` does not compare the
address curl connected to with the ones it checked (backlog 0865). `cv` and `sv` report folders keep the modes they
had: only `av`'s report repeats what private records say. On Windows the lock file's second-name check and the private
modes do nothing, as the system has neither in this form.
