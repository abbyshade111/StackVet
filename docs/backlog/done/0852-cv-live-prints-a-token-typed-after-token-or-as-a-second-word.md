# cv live prints a token typed after --token= or as a second word

**Status:** done, 23 December 2026

Found 23 December 2026 by the deep review of StackVet, ConfigVet, and AgentVet at the owner's word, checked against `main` at `a2d694c` and reproduced that day; the owner asked for the review's findings to be fixed in its order of priority. Written with its fix, not before: the repository is public, and `SECURITY.md` asks that a fault of this kind not be described in the open while it stands.

**What happens.** `cv live` takes its token from the environment alone, and refuses `--token` without saying its value. But `--token=<value>` did not match that refusal: it fell to "cv live does not know `<the whole argument>`", which printed the token on the screen, and into the log of any pipeline that ran it. A token pasted as a second word after the repository was printed the same way ("one at a time; `<the token>` is a second"), and so was one given where the provider's name goes.

**What to do.** Refuse `--token=` as `--token` is refused, and never say back a word that may be a token.

**Built, 23 December 2026.** `parse` in `crates/cv-cli/src/live.rs` refuses both forms of `--token` with the same words, names an unknown option only by its name (never what follows an `=`, and only when the name is short and has no underscore, as every token `cv` knows has one), and no longer says a second word back at all (ADR-157, Later, 23 December 2026). Tests: `crates/cv-cli/tests/live_token_words.rs`, with a token built from pieces at run time.
