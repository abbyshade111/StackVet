# cv check says nothing of a deployment file in a folder named like test code

**Status:** claimed by cloud session funny-thompson, 2026-12-29

`cv check` leaves out every file in a folder named `tests`, `fixtures`, `examples`, `samples`, and the like
(`crates/cv-rules/src/lib.rs`, `Folder::read`), and gives the outside tools only the files it read. It does not say so
anywhere: on 28 December 2026, over a folder holding a Dockerfile and `tests/fixtures/deploy/deployment.yaml`, whose
container runs privileged, neither the listing nor `report.json` named the second file. Trivy alone, with the options
`cv` gives it, reports 19 problems there, 18 of them in that file; `cv` reported one. The same file copied to `deploy/`
was read, and Trivy's 19 came back.

Leaving test code out may be right. Not saying it is not: a real deployment kept under `examples/` reads as if there were
none. When `stackvet.toml` names the folder as not the app, the listing goes further and says "Findings there still
count, and are listed apart", which was not so here.

`crates/cv-cli/tests/not_the_app.rs` holds the opposite of what `cv` does, and fails on `main` on the owner's Mac. Where
Trivy is not installed the test skips itself, so a green run elsewhere may have checked nothing.

What to do:

1. Name each deployment file left out for where it is, in the listing and among what was not examined, with the folder's
   name as the reason.
2. Decide whether a folder `stackvet.toml` names as not the app is read and listed apart, as the listing says, or left out
   and said to be. That is what counts as evidence, so it is a decision with a record; then make the test hold it.
3. Have the test run with Trivy somewhere on every pull request, or read a report Trivy wrote.
