# A report cannot be read by the OWASP Top 10 or the CWE Top 25

**Status:** done, 31 December 2026

**From** backlog 0897, which lists it among the smaller things `sv` does not do yet and asks that each be an item of its own. Proposed as ADR-193.

**What happens.** People who review an app often ask by one of two lists: the OWASP Top 10, or MITRE's CWE Top 25. `sv` grades against the ASVS, and nothing it writes answers in their terms. Every finding already
carries its CWE numbers (the numbers of the kinds of weakness it is), and both lists are lists of those numbers, so the answer is in the report and has to be worked out by hand.

**What to do.** `sv export --weaknesses`, beside `sv export --oscal`: one page, written when asked, from a report `sv` can show it wrote. It puts each finding under the categories its CWE numbers are on, by exact number, and lists
apart the findings on neither list.

**What it must not do** is read as a pass. Neither list is a standard an app can meet, and an empty category is not a clean one. So for each category the page also says how many of its weaknesses `sv`'s own rules for reading code
look for, and it names what did not run this time. Counted on 31 December 2026: the Top 10:2025 maps 249 weaknesses, and those rules look for about 40 of them, and for none of the five under logging.

**What it cannot say yet.** The checks written in Rust, which are most of those on the running app, declare their CWE numbers in about 45 files, so the page cannot count what they look for. It says so. Backlog 0869 would settle it.

**Built,** 31 December 2026: `sv export --weaknesses`, ADR-193, and the pipeline script keeps the page as `weakness-lists.md`. `report.json` gained `listed` on each finding, which says whether the report calls it a thing to fix.
Not built: the GitHub Action does not write the page (`action.yml` is code-owned, and one step of its own would do it), and the page cannot say what the checks written in Rust look for until backlog 0869.
