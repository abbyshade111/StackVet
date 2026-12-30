# An Express container is a finding though its start script sets NODE_ENV

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1058 on 30 December 2026. An app whose `package.json` has `"start": "NODE_ENV=production node app.js"`, in an
image whose `CMD` is `npm start`, runs in production. `cv` says it runs in development mode, because nothing in the Dockerfile sets
`NODE_ENV`. For a systemd service it reads the script and does not say so (backlog 1057).

**What to build.** The same for a container: what it starts, from `CMD`, `ENTRYPOINT`, and compose's or Kubernetes' own, is now kept
(`Unit::starts`, and `env_file`'s `Held::starts`). Where that is `npm`, `yarn`, or `pnpm`, a script that names `NODE_ENV` leaves the
answer not known, or, where it is the very script and sets one plain word, gives it.

**What makes it wrong if not looked at.** A script the container does not run says nothing: `"test": "NODE_ENV=test jest"` is in many
apps, and would hide the finding from each.
