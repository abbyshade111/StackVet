# A key in a file git ignores is described as a key in the code

**Status:** claimed by cloud session funny-thompson, 2026-12-29

**Found** 28 December 2026, at the owner's word ("work from the perspective of the user and the integration into
processes like RMF/System Security Plan management"), by running `sv` (`ebe1f6629`) on a throwaway app with a
throwaway signing key, and by reading how the owner's continuous-authorization pipeline and SSP tool use what `sv`
writes.

**What happens.** A private key in a folder `.gitignore` names, never committed, is reported with "Take the key out of the code ... one that has been
in the code is no longer secret". For that file it is not true, so there is no honest way to do or tick the line.

**What to do.** Ask git whether the file is ignored and was never committed (`crates/sv-check/src/git_history.rs` reads the history already). Keep
the finding, since a key on disk still matters, and say what is true: it is on this computer and not in the repository, a clone and CI will not
see it, and it wants moving or its own protection. When git cannot tell, keep today's words.
