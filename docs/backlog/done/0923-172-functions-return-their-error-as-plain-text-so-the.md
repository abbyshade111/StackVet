# 172 functions return their error as plain text, so the compiler cannot make a caller tell could not run from ran and found a problem

**Status:** done, 2027-01-02

**Found,** 25 December 2026, by a cloud session, when the owner asked which features of Rust the code does not
yet use. Counted the same day on `main`, over program code only. Filed at the owner's word.

**What happens.** 172 functions say what went wrong in a sentence of plain text (`Result<..., String>`). By crate:
`sv-check` 70, `sv-cli` 24, `sv-run` 15, `av-cli` 13, `cv-live` 13, `cv-cli` 11, and the rest under 6 each. The
files with the most are `crates/sv-cli/src/report_seal.rs` (10), `crates/sv-check/src/signed.rs`,
`crates/sv-check/src/report_seal.rs`, `crates/sv-check/src/seal.rs`, and `crates/sv-run/src/docker.rs` (8 each), and
`crates/cv-live/src/drift.rs` (7). Elsewhere the code uses `anyhow`, which also carries a sentence.

**Why it matters.** The first rule here is that something not assessed is never a pass and never a failure. With a
sentence for an error, the code that receives it cannot tell "this could not be run" from "this ran and found a
fault" except by reading the words, and nothing makes it do either. Where a caller must act on that difference,
the difference is kept only by care and by tests.

**What Rust offers.** An error can be an enum with one case per way of failing: could not run, ran and refused,
the file is not what it claims. A caller that takes it apart with `match` must say what it does for each case, and
the compiler stops the build when a new case is added and a caller has not answered it. No new dependency is
needed: an enum, with the words a person reads written once beside it.

**What to do.** Not all 172. Most of these sentences go straight to a person, and plain text is the right thing
for that.

1. **List the functions whose caller acts on what went wrong,** rather than only showing it: where a seal or a
   signature could not be checked against where it was checked and did not hold
   (`crates/sv-check/src/seal.rs`, `crates/sv-check/src/signed.rs`, both `report_seal.rs` files), where Docker was
   absent against where a container failed (`crates/sv-run/src/docker.rs`), and where `cv live` could not ask
   against where it asked and found drift (`crates/cv-live/src/drift.rs`). Say how many there are.
   **Part status:** done, 2027-01-02
2. **Give each of those an error type,** a file at a time, and have the callers match on it.
   **Part status:** done, 2027-01-02
3. **Look for any caller that reads an error's words to decide** (a `contains` on the text). Each one found is a
   fault of its own kind and gets an item.
   **Part status:** done, 2027-01-02

**What must not change.** The words a person reads stay as they are, unless they were wrong. A test for each
changed function holds that "could not run" still reaches the report as not assessed.

**Not looked at:** which callers, if any, decide by an error's words today. The count is of function signatures
only.

**Built,** 2 January 2027.

**Part 1, the list.** Thirteen places act on what went wrong rather than only showing it. Four already told the cases apart with a type and are left alone: a run's recorded seal (`seal::Checker::recorded`), a signature's list of trusted signers (`signed::Trust`), a container program that is missing against one that failed (`CannotRun`), and `cv live`'s comparison, where an error only ever means "not read" (`crates/cv-live/src/drift.rs`). The other nine did not.

**Part 2.** Those nine are changed, each with a type or a field of its own but for the Cloudflare one, which needed none. Five of them had said or done something wrong:

- **The app was blamed for being silent when it had not been asked.** After each group of questions `sv` asks whether the app still answers. When the container the question is sent from had gone, that read as an app that had stopped answering, a finding under V16.5.4. It is now *not assessed*, with why.
- **Tests that could not be started** were reported as no test command declared, or as failed (ADR-050, 2 January 2027).
- **A tests' report that could not be read** was said not to have been written.
- **`cv verify` and `av verify`** said "the seal does not hold", by their exit code, when this computer's own key could not be read (ADR-157 and ADR-034, 2 January 2027).
- **`cv live` stopped reading** a Cloudflare zone at any failure whose words held "limit", and did not say what it had left out.

The other four behaved as they should: the later checks of an emailed sign-in code, what `sv probe` does with an answer from an address it did not check, a report key two runs make at once, and a request whose head is too large for `av proxy`.

**Part 3.** Six callers read an error's own words, or a sentence of `sv`'s, to decide: the Cloudflare one, `sv probe`'s, the key's, the proxy's, the emailed code's later checks, and the page to read before going live. That last one is a seventh fault: it knew one of the two ways `sv` writes that a setting was loosened, so a setting loosened in an environment file was left off the page. All six now go by a type, or by the one place that writes the words. They were fixed here rather than filed.

**Left, with why.** A few places read another program's words, because that program says it nowhere else: `curl`'s for a refused connection and a certificate, Docker's and Podman's for their socket and their machine, and the settings reader's for an unknown name. One of them is a fault of its own, backlog 1102. Backlog 1103 is another place where something is skipped with no word said.

**Checked.** Each change was undone by itself, and a test went red each time. The tests use stand-ins for Docker and for Cloudflare; the running app's are in `crates/sv-run/src/docker/health_answered_tests.rs` and `crates/sv-run/src/docker/own_tests_tests.rs`. **Not checked:** a real container that goes away in the middle of a run.
