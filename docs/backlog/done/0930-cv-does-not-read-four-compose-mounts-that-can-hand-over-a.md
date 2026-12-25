# cv does not read four compose mounts that can hand over a home folder, a way in, or the host's Docker

**Status:** done, 25 December 2026

**Found,** 25 December 2026, while building backlog 0929 (a compose service handed a place where keys are kept),
which left each of these out on purpose; checked the same day against that build.

**What happens.** `cv check` names each of these mounts as read past, with no rule for it, and has no finding:

- **A home folder mounted whole** (`~:/home/app`, `/home/ana:/x`). It may hold `.ssh` and `.aws`, or nothing of the
  kind; `cv` reads the compose file, not the folder. A `${HOME}` alone is already not assessed.
- **A writable `authorized_keys`** (`~/.ssh/authorized_keys:/a`). It holds no private key, but whoever takes over
  the app can add a key of their own and sign in as that person. Root's own is already found, as a file of the host
  (backlog 0928).
- **An SSH agent's socket** (`${SSH_AUTH_SOCK}:/ssh-agent`). It does not hand the keys over, but it lets the
  container use them while it runs. The source is a variable, so today it is not assessed, in the socket rule's line.
- **A single program mounted from the host** (`/usr/bin/docker:/usr/bin/docker`), which backlog 0929 said could be
  decided there and was not. Read-only, it gives the container nothing the image could not hold; writable, it
  changes a program the host runs.

**What to do.** Decide, with a record, which of these is a finding and at what severity, and for the home folder
whether saying "it may hold keys" is evidence or only a note. Each is a small addition beside `key_store` and
`host_folder` in `crates/cv-rules/src/compose.rs`.

**Built, 25 December 2026,** at the owner's word. Decided (ADR-157, Later, 25 December 2026):

- **A home folder mounted whole** (`~`, `${HOME}`, `/home/ana`, `/Users/ana`) is a finding of the two host-folder
  rules: High when it may be changed, Medium read-only. "It may hold keys" is not the evidence: the finding rests on
  what a home folder is, a person's own files and the startup files that let someone in as them.
- **A writable `authorized_keys`** is a High finding of the writable rule; read-only it is none, root's included.
- **An SSH agent's socket** (`${SSH_AUTH_SOCK}`, or a socket named `ssh-auth.sock`) is a Medium finding of a rule of
  its own, `cv.compose-ssh-agent`.
- **A single program mounted from the host** is a High finding of the writable rule when it may be changed, and no
  finding read-only.

Tests: `crates/cv-rules/src/compose_home_and_agent_tests.rs` and
`crates/cv-cli/tests/check_compose_home_and_agent.rs`; each of fourteen guards was taken out in turn and at least
one test failed each time.
