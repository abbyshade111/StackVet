# A systemd service that sets NODE_ENV is not seen by the Express rule

**Status:** claimed by cloud session funny-thompson, 2026-12-30

**Found,** building backlog 1053 on 30 December 2026. `cv.express-node-env` asks whether an Express app runs with `NODE_ENV=production`. It looks
in Dockerfiles, compose files, Kubernetes manifests, and Terraform and CloudFormation containers. An app that systemd starts sets it in the
service: `Environment=NODE_ENV=production`, or a file named by `EnvironmentFile=`. `cv` reads the service now, for who it runs as, and
names `Environment` as read past, so the Express rule is not assessed for that app.

**What to build.** Judge each service that starts Node.js (`ExecStart=` runs `node`, `npm`, or the like) as a unit of that rule.

**What makes it wrong if not looked at.** `Environment=` takes several settings on a line, each with quotes of its own, and adds to those
before it; an empty one takes them all back. A setting in `EnvironmentFile=` takes the place of one in `Environment=`, and that file is
mostly only on the computer, so with one the rule cannot be settled. `PassEnvironment=` hands on what systemd itself was given, and
`UnsetEnvironment=` takes a setting out. The command can set it too (`/usr/bin/env NODE_ENV=production node app.js`).
systemd reads none of the app's `.env` files.
