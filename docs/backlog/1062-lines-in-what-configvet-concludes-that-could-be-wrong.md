# Lines in what ConfigVet concludes that could be wrong without a test going red

**Status:** partly done: the 16 lines other than judge.rs:314

**Found,** by the trial for backlog 0971 on 30 December 2026: `cargo mutants` 27.1.0 on the Mac made each of the 116
changes in the four files the new part `cv-judges` takes in (ADR-170, Later, 30 December 2026). `cv-live`'s and `cv-rules`'
own tests missed these 17. The 17 were then tried against the tests of the `cv` program, `cv-cli`, which caught four.

**What a line here means.** The one change named was made, every test still passed, and so that line could be wrong
without anything going red. It is evidence that a test is missing, not that the code is wrong.

**Read this one first.** `judge.rs:314` is where `cv live` could not read how many approvals a repository asks for, and
says so. With that guard gone the next arm answers, and where the rules bind administrators it gives credit: a
requirement called met on a number nobody read. No test of any crate notices.

**Missed by every test tried, 13:**

    crates/cv-live/src/judge.rs:314:28: replace match guard s.classic_approvals.is_none() with false in judge
    crates/cv-live/src/judge.rs:455:31: replace match guard environments.is_empty() with false in judge
    crates/cv-live/src/cloudflare_judge.rs:366:22: replace == with != in judge
    crates/cv-live/src/cloudflare_judge.rs:478:28: replace match guard rules.is_empty() with true in judge
    crates/cv-live/src/cloudflare_judge.rs:478:28: replace match guard rules.is_empty() with false in judge
    crates/cv-live/src/cloudflare_judge.rs:509:5: replace shown -> String with String::new()
    crates/cv-live/src/cloudflare_judge.rs:509:5: replace shown -> String with "xyzzy".into()
    crates/cv-live/src/lib.rs:165:9: replace <impl Drop for Curl>::drop with ()
    crates/cv-live/src/lib.rs:172:20: replace += with *= in <impl Transport for Curl>::get
    crates/cv-live/src/lib.rs:206:25: delete ! in <impl Transport for Curl>::get
    crates/cv-rules/src/outcome.rs:189:39: replace match guard assessed.reported_by.is_some() with false in Evidence::add
    crates/cv-rules/src/outcome.rs:210:5: replace cited -> String with String::new()
    crates/cv-rules/src/outcome.rs:210:5: replace cited -> String with "xyzzy".into()

**Caught by a test of `cv-cli` only, 4.** The weekly run asks a crate's own tests, so it will list these as well; the
remedy is a test beside the function:

    crates/cv-live/src/lib.rs:89:5: replace curl_program -> std::ffi::OsString with Default::default()
    crates/cv-live/src/lib.rs:171:9: replace <impl Transport for Curl>::get -> Result<Answer, String> with Ok(Default::default())
    crates/cv-live/src/lib.rs:172:20: replace += with -= in <impl Transport for Curl>::get
    crates/cv-live/src/lib.rs:208:12: delete ! in <impl Transport for Curl>::get

**From reading them, not yet shown by a test:**

- `lib.rs:165` removes the private folder the answers were written to. Without it they stay on the disk.
- `lib.rs:206` is where a redirect is read from what `curl` says. With the change a real redirect is dropped, so it is
  not followed: the fence still holds, and what is lost is the reason given.
- `outcome.rs:189` keeps a problem one rule reported from being reported again by another.
- `judge.rs:455` looks like a change that makes no difference: with no environments, the loop after it does nothing.
  `lib.rs:172` with `*=` gives every answer the same file name, each written over the last after it was read. Say so for
  these if a closer look agrees, and leave them.

**What to do.** For each line, break it by hand as the list says, and either write the test that goes red (in a sibling
test file, not at the end of a module's `mod tests`) or say why the change makes no difference.

**Done so far,** 30 December 2026, at the owner's word to take it first: `judge.rs:314`. `a_classic_count_not_read_is_not_assessed` in `crates/cv-live/src/judge_review_tests.rs` gives classic protection with no count, an empty one, and one that is not a number, and holds that none is credited or a finding; a count that was read is credited, which is the setup. With the guard taken out it goes red. The code was right and is unchanged. The other 16 lines are open.
