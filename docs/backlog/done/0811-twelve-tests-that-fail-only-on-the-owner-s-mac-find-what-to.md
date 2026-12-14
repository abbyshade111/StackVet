# Twelve tests that fail only on the owner's Mac: find what to install or change so they pass

**Status:** done, 14 December 2026

Filed at the owner's request, 12 December 2026: "review the tests that fail on the Mac and see if there are things I
can download or update so those tests no longer fail. No urgency, it can go at the end of the queue." Severity: low.
`main` is green in CI, and each of these fails the same way on `main` on the owner's Mac. They are noise in every
local run there, and they hide whether a change broke something those tests guard.

**The twelve, as of 12 December 2026** (a `cargo test --workspace` run on the owner's Mac, from a session's worktree,
with the sandbox off):

- `each_stored_7z_unpacks_to_exactly_what_it_says_in_py7zr` (`sv-check`): needs the Python package py7zr, which CI
  installs and the Mac does not have (`import py7zr` fails).
- Eleven that start containers:
  - `a_run_killed_outright_is_cleaned_up_by_the_next_one_and_said_to_be`
  - `a_second_run_is_refused_while_the_first_holds_the_folder_and_the_first_finishes`
  - `ctrl_c_during_a_run_removes_its_containers_and_network`
  - `ctrl_c_during_report_run_writes_no_report_and_removes_the_run`
  - `docker_mounts_a_folder_whose_name_holds_a_colon_and_a_comma`
  - `email_change_example::a_copy_without_the_password_check_is_found`
  - `email_change_example::the_example_asks_for_the_password_and_is_credited`
  - `host_cookie::a_host_prefixed_cookie_signs_the_browser_in_and_a_weakened_start_is_warned_about`
  - `loopback_start::an_app_listening_on_loopback_is_warned_about_and_named_as_the_likely_cause`
  - `loopback_start::the_same_app_listening_on_every_address_answers_and_is_not_warned_about`
  - `seen_record::what_the_running_app_answered_is_kept_with_no_credential_in_it`

**What is already known.** Colima and Docker are installed (Homebrew), and on 12 December 2026 Colima was running
(2 CPUs, 2 GiB of memory, a 100 GiB disk), with the `colima` Docker context selected. So the eleven do not fail for want
of Docker, and why they fail has not been looked into. Things to rule in or out: the run's `DOCKER_HOST` (the
`default` context points at `/var/run/docker.sock`, which Colima does not serve); a mount Colima's virtiofs refuses (one
test's folder name holds a colon and a comma); memory, with 2 GiB shared by the app's copy and its helpers; images
missing or out of date; and how long the tests wait, against Colima's start-up time.

**What to do.**

1. Run each of the twelve alone, with its output kept, and read why each fails. Look first at how CI's runners set
   things up (`.github/workflows/`), since there they pass.
2. For each, say what would make it pass on the Mac: something to install (py7zr, likely in a virtual environment
   rather than the system Python), a setting to change (Colima's memory, a Docker context, an environment variable),
   or a fault in the test itself. A test that cannot pass on a Mac at all should say so and skip with the reason,
   rather than fail.
3. Give the owner the list, with each step's size and what it changes. Install or change nothing on the owner's Mac
   without asking: the disk is nearly full (39 GiB free on 12 December 2026), and more memory for Colima comes out of
   the Mac's.
4. Once the owner has done what they choose, run the twelve again and record what each now does here, so sessions
   stop setting them aside as known failures.

**Done when** each of the twelve passes on the Mac or skips there with a reason, or the owner has chosen to leave it
failing and the reason is written here.

**Claimed 14 December 2026,** at the owner's word ("after that we can tackle the last backlog item to figure out fixes
for the 12 failing tests"). Steps 1 and 2 first: each of the twelve run alone, and why each fails read. Nothing is
installed or changed on the owner's Mac without asking (step 3).

**What each did, 14 December 2026.** Each was run alone, with the sandbox off, Colima running with its `colima` context,
and `DOCKER_HOST` unset. Docker, Colima's memory, the images, and the time the tests wait were all fine. There were two
causes:

- **The eleven that start containers: their folders were not shared with Colima.** Colima shares only the home folder
  with its machine (`mounts: []` in `~/.colima/default/colima.yaml`), and Docker mounts a folder it does not share as
  empty, or refuses it. Nine tests make their app's folder in Cargo's scratch folder beside the build, which sessions
  had under `/tmp/claude-502/sv-build`, and the two Ctrl-C tests and the mount test make theirs in the Mac's temporary
  folder, under `/private/var/folders`. With both under the home folder all eleven passed, with nothing installed and
  Colima's settings as they were. The mount test's colon and comma were never the problem: it was refused for where the
  folder was, not for its name.
- **The 7z test: py7zr was not installed.** Found on the way: `a_7z_whose_data_is_altered_is_refused_by_py7zr` passed
  on the Mac for the wrong reason, because the failed import looked like the refusal it waits for.

**What the owner chose,** when asked (14 December 2026): change nothing on the Mac for the eleven, and have sessions
build and keep their temporary folder under the home folder for those tests (CLAUDE.md, "Commands"), rather than share
`/tmp` with Colima; and install py7zr in a virtual environment, `~/.venvs/sv-tests` (28 MB), from the pinned,
hash-checked list CI uses. Recorded in ADR-019 and ADR-089, "Later, 14 December 2026".

**What was built.** Each of the eleven first checks that its app's folder reaches a container
(`sv_run::test_support::assert_reaches_containers`), and the two 7z tests first check that py7zr imports
(`needs_py7zr`). Each fails at its setup with the cause and what to do, rather than later with "the run never started
its app".

**What each now does on the owner's Mac,** 14 December 2026:

- Set up the old way (build under `/tmp`, no py7zr): all twelve fail at their setup, each naming the cause, and the
  altered-7z test fails with them rather than passing (16 tests in all: the twelve, the altered-7z test, and the three other `report_lock` tests, which make their folders the same way and now check them too).
- Set up as chosen: all twelve pass, with the other tests in their files (17 tests in the six runs, none failed).
