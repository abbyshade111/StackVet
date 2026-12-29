# The tools image carries seven known vulnerabilities, in packages Semgrep pins

**Status:** claimed by confident-feynman, 29 December 2026

**Found,** 29 December 2026: the owner saw seven vulnerabilities on GitHub's Security page. By PyPI's records, all seven are in
`tools-image/requirements.txt`. The session's access cannot read GitHub's own list, so that these are the same seven is taken
from the count and from no other list having any.

- **`mcp` 1.29.0, five,** fixed in 1.30.0: faults in serving, or connecting to, an MCP server. Semgrep loads this package each
  time it starts, and uses it for its own `semgrep mcp`, which `sv` never runs.
- **`wcmatch` 8.5.2, two,** fixed in 11.2 and 13.0: a crafted file name can take very long to match. Semgrep uses it to decide
  which files a rule reads, so the app being checked could reach these. `sv` stops a tool that takes too long and says that it
  did not run.

**Why no update fixes it.** Every recent Semgrep, 1.190.0 included, asks for exactly `mcp` 1.29.0 and for `wcmatch` 8. Dependabot
had moved both on (pull request 3033), and backlog 1015 put them back because `pip` then refused the list.

**What to do.** Install the fixed versions against what Semgrep asks for, and hold that Semgrep still does the same: a rule that
silently read fewer files would make a clean run worth less than it says. ADR-182 says why.
