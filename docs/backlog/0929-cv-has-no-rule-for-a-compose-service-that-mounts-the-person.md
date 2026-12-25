# cv has no rule for a compose service that mounts the person's own keys (~/.ssh, ~/.aws, ~/.kube)

**Status:** claimed by cloud session zen-edison, 25 December 2026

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
