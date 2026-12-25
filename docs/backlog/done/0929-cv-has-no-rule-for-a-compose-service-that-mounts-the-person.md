# cv has no rule for a compose service that mounts the person's own keys (~/.ssh, ~/.aws, ~/.kube)

**Status:** done, 25 December 2026

**Found,** 25 December 2026, while building backlog 0928 (a compose service that mounts the host's own folders),
which left it out on purpose; checked the same day against that build.

**What happens.** A compose service can be handed the keys of the person who runs it: `~/.ssh:/root/.ssh`,
`~/.aws:/root/.aws:ro`, `~/.kube`, `~/.docker/config.json`, `~/.gnupg`, or the same folders written whole
(`/home/ana/.ssh`). Whoever takes over the app's process can read the keys, read-only or not, and use them
elsewhere. `cv check` names each such mount as read past, with no rule for it, and has no finding. Backlog 0928's
list holds only `/root/.ssh` of these, because it is the host's own.

**Why it is an item of its own.** These are the person's credentials, not the host's folders: read-only does not
help, since reading a key is the harm, and the list is of names under a home folder (`~` or `/home/NAME`), not of
paths from the host's top. Some tools are for exactly this (a deploy container that pushes with the person's SSH
key), so the words must say what is handed over without calling the tool a fault, and `cv` has no way yet to set a
finding aside with a reason (backlog 0903).

**What to do.** Decide the list of folders and files, and one severity, with a record, and build the rule beside
`cv.compose-host-folder-readable`; a source written with a variable is not assessed. A single program mounted from
the host (`/usr/bin/docker`) is not read either, and could be decided here or in an item of its own.

**Built, 25 December 2026,** at the owner's word. Decided (ADR-157, Later, 25 December 2026):

- **One rule, `cv.compose-keys-mounted`, High, read-only or not** (CWE-668): reading a key is the harm. It cites no
  requirement.
- **A place is read by its names, in whatever home it is:** `.ssh`, `.aws`, `.kube`, `.azure`, `.gnupg`, `.docker`,
  `.config/gcloud`, `.config/gh`, an SSH private key by its name (`id_rsa`, `id_ed25519`), and the files `.netrc`,
  `.git-credentials`, `.pypirc`, `.pgpass`, and `.vault-token`.
- **What sits beside the keys and holds none is no finding** (`.ssh/known_hosts`, `.aws/config`), and stays named as
  read past.
- **Root's keys (`/root/.ssh`) are this rule's now,** High read-only too; backlog 0928 had them at Medium.
- A source written with a variable is not assessed, in the socket rule's line.

Tests: `crates/cv-rules/src/compose_keys_tests.rs` and `crates/cv-cli/tests/check_compose_keys.rs`; each of ten
guards was taken out in turn and at least one test failed each time. Not read: a home folder mounted whole, a key
under a name not on the list, a writable `authorized_keys`, and a single program mounted from the host
(`/usr/bin/docker`), which this item said could be decided here and was not. Those are backlog 0930.
