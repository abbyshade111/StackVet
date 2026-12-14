# Tests write into the computer's own stackvet folders: a crash note on every run, and a report key where there is none

**Status:** claimed by bold-roentgen, 14 December 2026

Found while building backlog 0816, 14 December 2026, by running `cargo test --workspace` on the owner's Mac with
`XDG_CONFIG_HOME` and `XDG_DATA_HOME` pointed at empty stand-in folders. Afterwards the stand-ins held
`config/stackvet/report-key` and `data/stackvet/history/crash-<seconds>.txt`. Without those settings, the same files go
to the person's own `~/.config/stackvet/` and `~/.local/share/stackvet/`. Severity: low. No report is wrong, but a test
run changes what `sv` shows its owner afterwards, and it touches a key.

**What happens.**

- **A crash note on every run.** `crates/sv-cli/tests/crash.rs` starts `sv` with `SV_PANIC_FOR_TEST` and leaves its home
  and data folders as they are. So each run of the tests leaves a real crash note (`version`, `command: none`, `place:
  crates/sv-cli/src/main.rs:145`) in the person's history folder, and the dashboard's health section reads those as
  crashes of theirs (`crates/sv-cli/src/crash_notes.rs`). The owner's Mac held 91 of them, all 66 bytes, on 14 December
  2026. `own_files.rs`, which crashes `sv` the same way, sets `XDG_DATA_HOME` and is right.
- **A report key.** Some test that seals a report folder lets `sv` use the person's own config folder. Where there is a
  `report-key` already, as on the owner's Mac (made 14 October 2026), test reports are sealed with the person's real key.
  Where there is none, the test makes one there. Which test does it was not found. Run each test program of `sv-cli`
  alone with `XDG_CONFIG_HOME` set to an empty folder, and see which one leaves a key.

**What to do.** Give each test that starts `sv` a home of its own (`HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and
`XDG_STATE_HOME` under its scratch folder). The natural place is `sv_cli::test_support::sv_command` (backlog 0816), with
the test programs that start `sv` without it moved onto it, plus a guard that fails on a new one that does not use it.
Break the guard to see it: with the home left as it is, a run leaves a crash note in a watched stand-in folder, and the
guard goes red.

**For the owner, not a session.** The 91 crash notes in `~/.local/share/stackvet/history` on the owner's Mac came from
test runs, not from the owner's own use of `sv`. Whether to remove them is the owner's choice.

**Done when** a whole `cargo test --workspace` leaves nothing in the person's own stackvet folders, and a guard fails
when a test starts `sv` with the person's own home.

**Claimed 14 December 2026,** at the owner's word ("Yes, claim 0817"). First, which tests write into the person's
own folders, found by running each test program alone against empty stand-in folders; then the fix and its guard.
